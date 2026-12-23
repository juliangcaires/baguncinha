//! Mover para a Lixeira do Windows e trazer de volta.
//!
//! Usa a mesma API do Explorer (`IFileOperation`). Pedir "mande para a Lixeira" não basta:
//! se o item não couber, o Windows apaga de vez. Por isso há três travas:
//! 1. `consultar` lê o limite e a configuração da Lixeira antes de começar;
//! 2. o `Vigia` recebe o aviso do Windows antes de cada exclusão e recusa a que não for
//!    para a Lixeira;
//! 3. depois de mover, conferimos se o Windows devolveu o endereço do item na Lixeira.
//!
//! `unsafe` aparece porque são chamadas diretas ao Windows, como um `DllImport` no C#.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use windows::core::{implement, Ref, Result as ResultadoWindows, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_SUCCESS, E_ABORT};
use windows::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD,
};
use windows::Win32::UI::Shell::{
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, SHCreateItemFromParsingName, SHQueryRecycleBinW, FILEOPERATION_FLAGS,
    FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
    FOF_NO_CONNECTED_ELEMENTS, FOF_SILENT, FOF_WANTNUKEWARNING, SHQUERYRBINFO,
    SIGDN_DESKTOPABSOLUTEPARSING, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};

use crate::disco;

const MB: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Lixeira {
    pub usado: u64,
    pub limite: u64,
}

/// Falha com um texto para a tela quando o disco não tem Lixeira ou ela está desligada.
pub fn consultar(raiz_do_disco: &str) -> Result<Lixeira, String> {
    if !disco::fixo(raiz_do_disco) {
        return Err("Este disco não tem Lixeira, e o app não apaga nada de vez.".into());
    }
    let volume = chave_do_volume(raiz_do_disco)
        .ok_or("Não deu para ler a configuração da Lixeira deste disco.")?;
    let politica = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    let desligada = numero(HKEY_CURRENT_USER, &volume, "NukeOnDelete") == Some(1)
        || numero(HKEY_CURRENT_USER, politica, "NoRecycleFiles") == Some(1)
        || numero(HKEY_LOCAL_MACHINE, politica, "NoRecycleFiles") == Some(1);
    if desligada {
        return Err(
            "A Lixeira deste disco está desligada no Windows, e o app não apaga nada de vez."
                .into(),
        );
    }

    let mut dados = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(&HSTRING::from(raiz_do_disco), &mut dados) }
        .map_err(|_| "O Windows não respondeu quanto espaço a Lixeira usa.")?;

    let limite = match numero(HKEY_CURRENT_USER, &volume, "MaxCapacity") {
        Some(megas) => u64::from(megas) * MB,
        // Lixeira nunca usada: o padrão do Windows fica um pouco acima de 5% do disco.
        None => disco::espaco(raiz_do_disco).map_or(0, |(total, _)| total / 20),
    };
    Ok(Lixeira {
        usado: dados.i64Size.max(0) as u64,
        limite,
    })
}

/// Onde o Windows guarda a configuração da Lixeira de cada disco.
fn chave_do_volume(raiz: &str) -> Option<String> {
    let mut nome = [0u16; 64];
    unsafe { GetVolumeNameForVolumeMountPointW(&HSTRING::from(raiz), &mut nome) }.ok()?;
    let nome = String::from_utf16_lossy(&nome);
    let guid = &nome[nome.find('{')?..=nome.find('}')?];
    Some(format!(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}"
    ))
}

fn numero(origem: HKEY, chave: &str, valor: &str) -> Option<u32> {
    let mut lido = 0u32;
    let mut tamanho = size_of::<u32>() as u32;
    let resultado = unsafe {
        RegGetValueW(
            origem,
            &HSTRING::from(chave),
            &HSTRING::from(valor),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut lido).cast()),
            Some(&mut tamanho),
        )
    };
    (resultado == ERROR_SUCCESS).then_some(lido)
}

/// Um item que o app moveu: de onde saiu e o endereço dele na Lixeira.
#[derive(Debug, Clone)]
pub struct Movido {
    pub origem: PathBuf,
    na_lixeira: String,
}

pub fn mover(caminho: &Path) -> Result<Movido, String> {
    let aviso = Arc::new(Mutex::new(Aviso::default()));
    let vigia: IFileOperationProgressSink = Vigia(aviso.clone()).into();
    let resultado = com_operacao(
        FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING,
        |operacao| unsafe { operacao.DeleteItem(&item(caminho.as_os_str())?, &vigia) },
    );

    let aviso = std::mem::take(&mut *aviso.lock().unwrap());
    if let Some(na_lixeira) = aviso.na_lixeira {
        return Ok(Movido {
            origem: caminho.to_path_buf(),
            na_lixeira,
        });
    }
    if aviso.recusado {
        return Err("não cabe na Lixeira, então ficou onde estava".into());
    }
    Err(match resultado {
        Err(erro) => explicar(&erro),
        Ok(()) if caminho.exists() => "está em uso ou sem permissão".into(),
        Ok(()) => "saiu do lugar, mas o Windows não confirmou que foi para a Lixeira".into(),
    })
}

/// Nunca substitui: se já existe algo no lugar original, o item fica na Lixeira.
pub fn restaurar(movido: &Movido) -> Result<(), String> {
    let (Some(pasta), Some(nome)) = (movido.origem.parent(), movido.origem.file_name()) else {
        return Err("não tem pasta de origem".into());
    };
    if movido.origem.symlink_metadata().is_ok() {
        return Err("já existe outro item com esse nome no lugar original".into());
    }
    if !pasta.is_dir() {
        return Err("a pasta de origem não existe mais".into());
    }
    com_operacao(FILEOPERATION_FLAGS(0), |operacao| unsafe {
        let origem = item(movido.na_lixeira.as_ref())?;
        operacao.MoveItem(
            &origem,
            &item(pasta.as_os_str())?,
            &HSTRING::from(nome),
            None,
        )
    })
    .map_err(|_| "não está mais na Lixeira")?;
    if movido.origem.symlink_metadata().is_err() {
        return Err("o Windows não conseguiu trazer de volta".into());
    }
    Ok(())
}

/// Prepara o COM, monta uma operação sem janelas, executa e desfaz a preparação.
fn com_operacao(
    extras: FILEOPERATION_FLAGS,
    montar: impl FnOnce(&IFileOperation) -> ResultadoWindows<()>,
) -> ResultadoWindows<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // Função interna para os objetos COM serem soltos antes do `CoUninitialize`.
        let executar = || {
            let operacao: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            // NO_CONNECTED_ELEMENTS: sem isso, apagar "a.html" levaria junto "a_arquivos".
            operacao.SetOperationFlags(
                FOF_ALLOWUNDO
                    | FOF_NOCONFIRMATION
                    | FOF_NOERRORUI
                    | FOF_SILENT
                    | FOF_NO_CONNECTED_ELEMENTS
                    | FOFX_EARLYFAILURE
                    | extras,
            )?;
            montar(&operacao)?;
            operacao.PerformOperations()
        };
        let resultado = executar();
        CoUninitialize();
        resultado
    }
}

fn item(caminho: &std::ffi::OsStr) -> ResultadoWindows<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(caminho), None) }
}

fn explicar(erro: &windows::core::Error) -> String {
    match erro.code().0 as u32 {
        0x8007_0005 | 0x8027_0022 => "o Windows negou o acesso".into(),
        0x8007_0020 | 0x8027_0027 => "está aberto em outro programa".into(),
        0x8007_0002 | 0x8007_0003 => "não está mais lá".into(),
        _ => format!("o Windows recusou: {}", erro.message()),
    }
}

#[derive(Default)]
struct Aviso {
    na_lixeira: Option<String>,
    recusado: bool,
}

/// Objeto que o Windows chama durante a operação. Só dois avisos interessam; os outros
/// existem porque a interface COM exige.
#[implement(IFileOperationProgressSink)]
struct Vigia(Arc<Mutex<Aviso>>);

impl IFileOperationProgressSink_Impl for Vigia_Impl {
    fn PreDeleteItem(&self, sinais: u32, _: Ref<IShellItem>) -> ResultadoWindows<()> {
        if sinais & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.0.lock().unwrap().recusado = true;
            return Err(E_ABORT.into());
        }
        Ok(())
    }

    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: HRESULT,
        na_lixeira: Ref<IShellItem>,
    ) -> ResultadoWindows<()> {
        if let Some(item) = na_lixeira.as_ref() {
            unsafe {
                let nome = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?;
                self.0.lock().unwrap().na_lixeira = nome.to_string().ok();
                CoTaskMemFree(Some(nome.0.cast()));
            }
        }
        Ok(())
    }

    fn StartOperations(&self) -> ResultadoWindows<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> ResultadoWindows<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> ResultadoWindows<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> ResultadoWindows<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> ResultadoWindows<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> ResultadoWindows<()> {
        Ok(())
    }
}
