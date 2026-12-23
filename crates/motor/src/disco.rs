//! Discos do computador e o espaço livre de cada um.

use std::path::{Component, Path};

use serde::Serialize;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};

#[derive(Debug, Clone, Serialize)]
pub struct Disco {
    /// `C:\`
    pub raiz: String,
    pub nome: String,
    pub total: u64,
    pub livre: u64,
}

// Números que `GetDriveTypeW` devolve.
const REMOVIVEL: u32 = 2;
const FIXO: u32 = 3;

/// Discos internos e removíveis que respondem. Rede e CD ficam de fora.
pub fn listar() -> Vec<Disco> {
    // Cada bit é uma letra: bit 0 = A, bit 1 = B...
    let letras = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| letras & (1 << bit) != 0)
        .map(|bit| format!("{}:\\", (b'A' + bit) as char))
        .filter(|raiz| [REMOVIVEL, FIXO].contains(&tipo(raiz)))
        .filter_map(|raiz| {
            let (total, livre) = espaco(&raiz)?;
            Some(Disco {
                nome: nome(&raiz),
                raiz,
                total,
                livre,
            })
        })
        .collect()
}

/// `C:\` a partir de qualquer caminho dentro dele. `None` em caminhos de rede.
pub fn raiz_do_disco(caminho: &Path) -> Option<String> {
    match caminho.components().next()? {
        Component::Prefix(prefixo) => {
            let texto = prefixo.as_os_str().to_string_lossy();
            let texto = texto.trim_start_matches(r"\\?\");
            texto.ends_with(':').then(|| format!("{texto}\\"))
        }
        _ => None,
    }
}

pub fn fixo(raiz: &str) -> bool {
    tipo(raiz) == FIXO
}

/// Total e livre, em bytes.
pub fn espaco(raiz: &str) -> Option<(u64, u64)> {
    let mut total = 0;
    let mut livre = 0;
    unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(raiz),
            Some(&mut livre),
            Some(&mut total),
            None,
        )
    }
    .ok()?;
    Some((total, livre))
}

fn tipo(raiz: &str) -> u32 {
    unsafe { GetDriveTypeW(&HSTRING::from(raiz)) }
}

fn nome(raiz: &str) -> String {
    let mut texto = [0u16; 261];
    let lido = unsafe {
        GetVolumeInformationW(
            &HSTRING::from(raiz),
            Some(&mut texto),
            None,
            None,
            None,
            None,
        )
    };
    let fim = texto.iter().position(|&letra| letra == 0).unwrap_or(0);
    if lido.is_err() || fim == 0 {
        return "Disco".into();
    }
    String::from_utf16_lossy(&texto[..fim])
}
