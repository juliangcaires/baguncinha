//! Discos e atalhos para o Explorer e as ferramentas do Windows.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use motor::agregacao::{categoria, extensao};
use motor::disco::{self, Disco};
use motor::{Arvore, Id, Tipo};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use windows::core::{w, HSTRING};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::analise::nome;
use crate::estado::{Estado, Resposta};
use crate::limpar::caminho_do_item;

/// Diz ao novo app para esperar este fechar, porque só um pode ficar aberto.
pub const AGUARDAR: &str = "--aguardar";

/// Pasta recebida ao abrir o app, como em `baguncinha.exe C:\Repos`.
#[tauri::command(async)]
pub fn pasta_inicial() -> Option<String> {
    std::env::args().skip(1).find(|arg| arg != AGUARDAR)
}

#[tauri::command(async)]
pub fn discos() -> Vec<Disco> {
    disco::listar()
}

/// `None` se a pessoa fechar a janela sem escolher.
#[tauri::command(async)]
pub fn escolher_pasta(app: AppHandle) -> Option<String> {
    let pasta = app
        .dialog()
        .file()
        .set_title("Escolha a pasta para analisar")
        .blocking_pick_folder()?;
    Some(pasta.to_string())
}

/// Abre uma pasta no Explorer ou mostra onde um arquivo está.
#[tauri::command(async)]
pub fn abrir_pasta(estado: State<Estado>, id: Id) -> Resposta<()> {
    let (caminho, tipo) = caminho_do_item(&estado, id)?;
    if tipo == Tipo::Pasta {
        abrir_no_explorer("", &caminho)
    } else {
        abrir_no_explorer("/select,", &caminho)
    }
}

/// Abre no programa padrão, só para mídia e documentos: um duplicado `.exe` não pode
/// ser executado por engano.
#[tauri::command(async)]
pub fn reproduzir(estado: State<Estado>, id: Id) -> Resposta<()> {
    let (caminho, tipo) = caminho_do_item(&estado, id)?;
    let extensao = extensao(caminho.file_name().unwrap_or_default());
    let imagem = [
        "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic",
    ];
    let audio = ["mp3", "wav", "flac", "ogg", "m4a"];
    let segura = categoria(&extensao) == "Vídeo"
        || extensao == "pdf"
        || imagem.contains(&extensao.as_str())
        || audio.contains(&extensao.as_str());
    if tipo != Tipo::Arquivo || !segura {
        return Err("Este tipo de arquivo não abre por aqui. Use Abrir pasta.".into());
    }
    abrir_no_explorer("", &caminho)
}

#[tauri::command(async)]
pub fn abrir_lixeira() -> Resposta<()> {
    executar(Command::new(do_windows("explorer.exe")).arg("shell:RecycleBinFolder"))
}

#[tauri::command(async)]
pub fn abrir_limpeza_de_disco() -> Resposta<()> {
    executar(&mut Command::new(do_windows(r"System32\cleanmgr.exe")))
}

/// Mostra o aviso do Windows (UAC). Se a pessoa aceitar, este app fecha e o outro abre.
#[tauri::command(async)]
pub fn reabrir_como_administrador(app: AppHandle, estado: State<Estado>) -> Resposta<()> {
    if estado.ocupado.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Espere a limpeza terminar".into());
    }
    let programa = std::env::current_exe().map_err(|erro| erro.to_string())?;
    // O novo app abre já na mesma pasta. `nome` não termina em barra, que estragaria as aspas.
    let argumentos = match estado.sessao() {
        Ok(sessao) => format!(
            "{AGUARDAR} \"{}\"",
            nome(&sessao.scan.arvore(), Arvore::RAIZ)
        ),
        Err(_) => AGUARDAR.to_string(),
    };
    // Só o `ShellExecuteW` com "runas" pede permissão de administrador ao Windows.
    let resultado = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            &HSTRING::from(programa.as_os_str()),
            &HSTRING::from(argumentos),
            None,
            SW_SHOWNORMAL,
        )
    };
    // Regra antiga do Windows: até 32 é erro, como a pessoa ter recusado.
    if resultado.0 as isize <= 32 {
        return Err("O Windows não abriu como administrador".into());
    }
    app.exit(0);
    Ok(())
}

fn abrir_no_explorer(opcao: &str, caminho: &Path) -> Resposta<()> {
    // O Explorer tem regras próprias de aspas. Nomes no Windows nunca contêm aspas,
    // então elas não têm como fechar antes da hora.
    let argumento = format!("{opcao}\"{}\"", caminho.display());
    executar(Command::new(do_windows("explorer.exe")).raw_arg(argumento))
}

/// Caminho completo, para não executar um programa de mesmo nome de outra pasta.
fn do_windows(programa: &str) -> std::path::PathBuf {
    let pasta = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&pasta).join(programa)
}

fn executar(comando: &mut Command) -> Resposta<()> {
    comando
        .spawn()
        .map(|_| ())
        .map_err(|erro| format!("O Windows não abriu: {erro}"))
}
