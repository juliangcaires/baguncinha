//! Jogos e programas instalados, pelo que a Steam, a Epic e o Windows informam.
//! Aqui só se lê. Quem desinstala é a loja ou o próprio Windows.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

use crate::{disco, protecao};

#[derive(Debug, Clone)]
pub struct Programa {
    /// Identifica o programa entre um comando e outro, como `steam:730`.
    pub chave: String,
    pub nome: String,
    pub pasta: PathBuf,
    pub jogo: bool,
    pub uso: Uso,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uso {
    /// Só a Steam conta quando um jogo foi aberto.
    Desconhecido,
    /// A Steam não tem registro de abertura.
    Nunca,
    /// Segundos desde 1970.
    Em(i64),
}

const DESINSTALAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const DESINSTALAR_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// Fabricantes que, no registro do Windows, só têm jogos e os programas que os abrem.
const DE_JOGOS: [&str; 7] = [
    "riot games",
    "gog.com",
    "ubisoft",
    "electronic arts",
    "rockstar games",
    "blizzard entertainment",
    "mojang",
];
const NAO_SAO_JOGOS: [&str; 7] = [
    "launcher",
    "client",
    "connect",
    "anti-cheat",
    "vanguard",
    "galaxy",
    "ea app",
];
/// Peças de que o Windows e outros programas dependem. Não faz sentido sugerir.
const DO_WINDOWS: [&str; 2] = ["microsoft edge", "riot vanguard"];

pub fn listar() -> Vec<Programa> {
    let mut programas = da_steam();
    programas.extend(da_epic());
    programas.extend(do_xbox());
    programas.extend(do_windows());
    // O mesmo jogo aparece na Steam e no Windows. Fica o primeiro, que sabe mais.
    let mut vistas = std::collections::HashSet::new();
    programas.retain(|programa| vistas.insert(protecao::partes(&programa.pasta)));
    programas
}

fn da_steam() -> Vec<Programa> {
    let pasta = CURRENT_USER
        .open(r"Software\Valve\Steam")
        .and_then(|chave| chave.get_string("SteamPath"));
    let Ok(pasta) = pasta else { return Vec::new() };
    let arquivo = Path::new(&pasta).join(r"steamapps\libraryfolders.vdf");
    let bibliotecas = fs::read_to_string(arquivo).unwrap_or_default();
    campos(&bibliotecas)
        .filter(|(nome, _)| *nome == "path")
        .map(|(_, caminho)| PathBuf::from(caminho.replace(r"\\", r"\")).join("steamapps"))
        .flat_map(|biblioteca| {
            arquivos_com(&biblioteca, "acf")
                .into_iter()
                .filter_map(move |texto| jogo_da_steam(&texto, &biblioteca))
        })
        .collect()
}

/// Lê um `appmanifest_730.acf`, o arquivo que a Steam mantém para cada jogo.
pub fn jogo_da_steam(texto: &str, biblioteca: &Path) -> Option<Programa> {
    let campo = |nome: &str| {
        campos(texto)
            .find(|(achado, _)| achado.eq_ignore_ascii_case(nome))
            .map(|(_, valor)| valor)
    };
    let numero: u32 = campo("appid")?.parse().ok()?;
    let nome = campo("name")?;
    // Componentes que a Steam instala para os jogos funcionarem.
    if nome.starts_with("Steamworks") || nome.starts_with("Proton") {
        return None;
    }
    let uso = match campo("LastPlayed").and_then(|data| data.parse().ok()) {
        Some(0) => Uso::Nunca,
        Some(data) => Uso::Em(data),
        None => Uso::Desconhecido,
    };
    Some(Programa {
        chave: format!("steam:{numero}"),
        nome: nome.to_string(),
        pasta: biblioteca.join("common").join(campo("installdir")?),
        jogo: true,
        uso,
    })
}

/// Pares `"nome"  "valor"`, um por linha, do formato de texto da Steam.
fn campos(texto: &str) -> impl Iterator<Item = (&str, &str)> {
    texto.lines().filter_map(|linha| {
        let mut partes = linha.trim().split('"');
        // "nome" espaço "valor" vira: vazio, nome, espaço, valor.
        Some((partes.nth(1)?, partes.nth(1)?))
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ManifestoDaEpic {
    display_name: String,
    install_location: String,
    app_name: String,
}

fn da_epic() -> Vec<Programa> {
    let dados = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
    let pasta = Path::new(&dados).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    arquivos_com(&pasta, "item")
        .iter()
        .filter_map(|texto| serde_json::from_str::<ManifestoDaEpic>(texto).ok())
        .filter_map(|jogo| {
            Some(Programa {
                chave: format!("epic:{}", jogo.app_name),
                nome: jogo.display_name,
                pasta: pasta_valida(&jogo.install_location)?,
                jogo: true,
                uso: Uso::Desconhecido,
            })
        })
        .collect()
}

/// O app Xbox instala cada jogo em `XboxGames`, na raiz de um disco.
fn do_xbox() -> Vec<Programa> {
    disco::listar()
        .iter()
        .filter_map(|disco| fs::read_dir(Path::new(&disco.raiz).join("XboxGames")).ok())
        .flat_map(|itens| itens.flatten())
        // `GameSave` guarda o progresso dos jogos.
        .filter(|item| item.path().is_dir() && item.file_name() != "GameSave")
        .map(|item| {
            let nome = item.file_name().to_string_lossy().into_owned();
            Programa {
                chave: format!("xbox:{nome}"),
                nome,
                pasta: item.path(),
                jogo: true,
                uso: Uso::Desconhecido,
            }
        })
        .collect()
}

/// A mesma lista de "Aplicativos instalados" das Configurações.
fn do_windows() -> Vec<Programa> {
    let origens = [
        (LOCAL_MACHINE, DESINSTALAR),
        (LOCAL_MACHINE, DESINSTALAR_32),
        (CURRENT_USER, DESINSTALAR),
    ];
    let mut programas = Vec::new();
    for (origem, caminho) in origens {
        let Ok(lista) = origem.open(caminho) else {
            continue;
        };
        let Ok(chaves) = lista.keys() else { continue };
        for chave in chaves {
            let Ok(dados) = lista.open(&chave) else {
                continue;
            };
            let texto = |nome: &str| dados.get_string(nome).unwrap_or_default();
            let nome = texto("DisplayName");
            let Some(pasta) = pasta_valida(&texto("InstallLocation")) else {
                continue;
            };
            let essencial = DO_WINDOWS
                .iter()
                .any(|inicio| nome.to_lowercase().starts_with(inicio));
            if !nome.is_empty() && !essencial {
                programas.push(Programa {
                    jogo: parece_jogo(&nome, &texto("Publisher")),
                    chave: format!("windows:{chave}"),
                    nome,
                    pasta,
                    uso: Uso::Desconhecido,
                });
            }
        }
    }
    programas
}

fn parece_jogo(nome: &str, fabricante: &str) -> bool {
    let (nome, fabricante) = (nome.to_lowercase(), fabricante.to_lowercase());
    DE_JOGOS.iter().any(|jogos| fabricante.contains(jogos))
        && !NAO_SAO_JOGOS.iter().any(|outro| nome.contains(outro))
}

/// Alguns instaladores gravam aspas, barra trocada ou uma pasta genérica demais, como
/// `C:\Program Files`, que somaria programas dos outros.
fn pasta_valida(texto: &str) -> Option<PathBuf> {
    let pasta = PathBuf::from(texto.trim_matches('"').replace('/', r"\"));
    let partes = protecao::partes(&pasta);
    let generica = partes.len() < 2 && protecao::do_sistema(&partes);
    let do_windows = partes.first().is_some_and(|parte| parte == "windows");
    (pasta.is_absolute() && !partes.is_empty() && !generica && !do_windows).then_some(pasta)
}

/// Conteúdo dos arquivos com a extensão. Pasta que não existe vira lista vazia.
fn arquivos_com(pasta: &Path, extensao: &str) -> Vec<String> {
    let Ok(itens) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    itens
        .flatten()
        .map(|item| item.path())
        .filter(|caminho| caminho.extension().is_some_and(|achada| achada == extensao))
        .filter_map(|caminho| fs::read_to_string(caminho).ok())
        .collect()
}
