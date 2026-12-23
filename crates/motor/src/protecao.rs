//! Diz o que pode ser limpo. É a única fonte dessa resposta: a interface só mostra.

use std::path::{Component, Path};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Protecao {
    Livre,
    /// Só entra na limpeza se a pessoa liberar o item, digitando o nome dele.
    Protegido,
    /// Nunca entra na limpeza.
    Bloqueado,
}

/// Primeira pasta depois do disco, em minúsculas.
const DO_SISTEMA: [&str; 8] = [
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "recovery",
    "boot",
    "$recycle.bin",
    "system volume information",
];

/// Arquivos na raiz do disco que o Windows mantém.
const ARQUIVOS_DO_SISTEMA: [&str; 6] = [
    "pagefile.sys",
    "hiberfil.sys",
    "swapfile.sys",
    "bootmgr",
    "bootnxt",
    "dumpstack.log.tmp",
];

/// Pastas pessoais dentro de `C:\Users\<nome>`. O que há dentro delas é livre.
const PESSOAIS: [&str; 7] = [
    "desktop",
    "documents",
    "downloads",
    "music",
    "onedrive",
    "pictures",
    "videos",
];

/// Espera um caminho absoluto.
pub fn nivel(caminho: &Path) -> Protecao {
    let partes = partes(caminho);
    let partes: Vec<&str> = partes.iter().map(String::as_str).collect();
    match partes.as_slice() {
        // A raiz do disco, a pasta de usuários e a de cada usuário.
        [] | ["users"] | ["users", _] => Protecao::Bloqueado,
        [unica] if DO_SISTEMA.contains(unica) || ARQUIVOS_DO_SISTEMA.contains(unica) => {
            Protecao::Bloqueado
        }
        [primeira, ..] if DO_SISTEMA.contains(primeira) => Protecao::Protegido,
        ["users", _, "appdata"] | ["users", _, "appdata", _] => Protecao::Bloqueado,
        ["users", _, arquivo] if arquivo.starts_with("ntuser.") => Protecao::Bloqueado,
        ["users", _, pasta] if PESSOAIS.contains(pasta) => Protecao::Protegido,
        _ => Protecao::Livre,
    }
}

/// Texto para mostrar ao lado do cadeado.
pub fn motivo(caminho: &Path) -> &'static str {
    match nivel(caminho) {
        Protecao::Livre => "",
        Protecao::Protegido if do_sistema(&partes(caminho)) => {
            "Fica numa pasta do Windows ou de programas instalados. Apagar pode quebrar algum deles."
        }
        Protecao::Protegido => "É uma das suas pastas pessoais, com tudo que você guarda nela.",
        Protecao::Bloqueado => "O Windows usa este item para funcionar, então ele não pode ser limpo aqui.",
    }
}

/// Usada pela limpeza automática, que não oferece nada de dentro do sistema.
pub(crate) fn do_sistema(partes: &[String]) -> bool {
    partes
        .first()
        .is_some_and(|primeira| DO_SISTEMA.contains(&primeira.as_str()))
}

/// Nomes das pastas do caminho, em minúsculas e sem o disco.
pub(crate) fn partes(caminho: &Path) -> Vec<String> {
    caminho
        .components()
        .filter_map(|parte| match parte {
            Component::Normal(nome) => Some(nome.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect()
}

#[cfg(all(test, windows))]
mod testes {
    use super::*;

    fn conferir(esperado: Protecao, caminhos: &[&str]) {
        for caminho in caminhos {
            assert_eq!(nivel(Path::new(caminho)), esperado, "{caminho}");
        }
    }

    #[test]
    fn classifica_pastas_do_sistema_e_pessoais() {
        conferir(
            Protecao::Bloqueado,
            &[
                r"C:\",
                r"c:\WINDOWS",
                r"D:\Program Files",
                r"C:\pagefile.sys",
                r"C:\Users",
                r"C:\Users\ana",
                r"C:\Users\ana\AppData\Local",
                r"C:\Users\ana\NTUSER.DAT",
                r"\\servidor\pasta",
            ],
        );
        conferir(
            Protecao::Protegido,
            &[
                r"C:\Windows\Temp\x",
                r"\\?\C:\Program Files\App",
                r"C:\Users\ana\Documents",
            ],
        );
        conferir(
            Protecao::Livre,
            &[
                r"C:\Repos\Windows",
                r"C:\WindowsAntigo",
                r"C:\Users\ana\Documents\video.mp4",
                r"C:\Users\ana\AppData\Local\npm-cache",
            ],
        );
    }
}
