//! O relatório do scan e o atalho para desinstalar pela loja ou pelo Windows.

use motor::programas;
use motor::relatorio::{self, Conjunto, Relatorio};
use motor::{disco, lixeira, Arvore, Id};
use serde::Serialize;
use tauri::State;
use windows::core::{w, HSTRING};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::analise::{caminho, item, Item};
use crate::estado::{agora, Estado, Resposta};

/// Quantos nomes a tela mostra de cada conjunto.
const EXEMPLOS: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatorioDaTela {
    #[serde(flatten)]
    relatorio: Relatorio,
    exemplos: Exemplos,
    na_lixeira: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Exemplos {
    maiores: Vec<Exemplo>,
    instaladores: Vec<Exemplo>,
    instaladores_de_jogos: Vec<Exemplo>,
    downloads_parados: Vec<Exemplo>,
    recriavel: Vec<Exemplo>,
    esquecidos: Vec<Exemplo>,
    discos_virtuais: Vec<Exemplo>,
}

#[derive(Serialize)]
struct Exemplo {
    #[serde(flatten)]
    item: Item,
    pai: Id,
    pasta: String,
}

#[tauri::command(async)]
pub fn relatorio(estado: State<Estado>) -> Resposta<RelatorioDaTela> {
    let sessao = estado.sessao()?;
    // Lê o registro antes de pegar as travas, para não segurar as outras telas.
    let programas = programas::listar();
    let selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    let agora = agora();
    let relatorio = relatorio::montar(&arvore, &programas, agora);
    let exemplos = |conjunto: &Conjunto| -> Vec<Exemplo> {
        let maiores = conjunto.ids.iter().take(EXEMPLOS);
        maiores
            .map(|&id| {
                let pai = arvore.no(id).pai.unwrap_or(Arvore::RAIZ);
                Exemplo {
                    item: item(&arvore, &selecao, id, agora),
                    pai,
                    pasta: caminho(&arvore, pai),
                }
            })
            .collect()
    };
    let na_lixeira = disco::raiz_do_disco(&arvore.caminho(Arvore::RAIZ))
        .and_then(|raiz| lixeira::consultar(&raiz).ok())
        .map_or(0, |lixeira| lixeira.usado);
    Ok(RelatorioDaTela {
        exemplos: Exemplos {
            maiores: exemplos(&relatorio.maiores),
            instaladores: exemplos(&relatorio.instaladores),
            instaladores_de_jogos: exemplos(&relatorio.instaladores_de_jogos),
            downloads_parados: exemplos(&relatorio.downloads_parados),
            recriavel: exemplos(&relatorio.recriavel),
            esquecidos: exemplos(&relatorio.esquecidos),
            discos_virtuais: exemplos(&relatorio.discos_virtuais),
        },
        relatorio,
        na_lixeira,
    })
}

/// Abre a tela de desinstalar. A decisão final é da pessoa, na Steam ou no Windows.
#[tauri::command(async)]
pub fn desinstalar(chave: String) -> Resposta<()> {
    // Só aceita o que está instalado, em vez de abrir qualquer endereço que a tela mandar.
    if !programas::listar().iter().any(|p| p.chave == chave) {
        return Err("Este programa não está mais instalado. Escaneie de novo.".into());
    }
    let endereco = match chave.strip_prefix("steam:") {
        Some(numero) => format!("steam://uninstall/{numero}"),
        None => "ms-settings:appsfeatures".to_string(),
    };
    let endereco = HSTRING::from(endereco);
    let resultado =
        unsafe { ShellExecuteW(None, w!("open"), &endereco, None, None, SW_SHOWNORMAL) };
    // Regra antiga do Windows: até 32 é erro.
    if resultado.0 as isize <= 32 {
        return Err("O Windows não abriu a tela de desinstalar".into());
    }
    Ok(())
}
