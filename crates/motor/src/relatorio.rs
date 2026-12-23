//! Junta o scan com os programas instalados e aponta o que vale a pena olhar.
//! Só devolve fatos. As frases ficam na interface.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::agregacao::{categoria, extensao, DIA};
use crate::arvore::{Arvore, Id, Tipo};
use crate::lixo::{self, TipoLixo};
use crate::programas::{Programa, Uso};
use crate::protecao::{self, Protecao};

const GB: u64 = 1024 * 1024 * 1024;
const GRANDE: u64 = GB / 2;

/// Cada byte do disco entra em um grupo só, então a soma dá o total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Grupo {
    Jogos,
    Programas,
    Windows,
    Projetos,
    Recriavel,
    DiscosVirtuais,
    Midia,
    Documentos,
    Lixeira,
    Outros,
}

#[derive(Debug, Serialize)]
pub struct Parte {
    pub grupo: Grupo,
    pub tamanho: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instalado {
    pub id: Id,
    /// `None` num jogo reconhecido só pelos arquivos: não há quem o desinstale.
    pub chave: Option<String>,
    pub nome: String,
    pub tamanho: u64,
    pub ultimo_uso: Option<i64>,
    pub nunca_aberto: bool,
}

/// Itens que dá para mandar juntos para a revisão.
#[derive(Debug, Default, Serialize)]
pub struct Conjunto {
    pub ids: Vec<Id>,
    pub tamanho: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relatorio {
    pub tamanho: u64,
    pub arquivos: u64,
    pub partes: Vec<Parte>,
    /// Os maiores itens logo dentro da pasta escaneada.
    pub maiores: Conjunto,
    pub jogos: Vec<Instalado>,
    pub programas: Vec<Instalado>,
    /// Instaladores em Downloads há mais de 30 dias.
    pub instaladores: Conjunto,
    /// Pastas com `setup.exe` e os dados do jogo, que sobram depois de instalar.
    pub instaladores_de_jogos: Conjunto,
    /// O resto de Downloads que não muda há mais de 6 meses.
    pub downloads_parados: Conjunto,
    pub recriavel: Conjunto,
    /// Arquivos grandes da pessoa, sem mudança há mais de 1 ano.
    pub esquecidos: Conjunto,
    pub discos_virtuais: Conjunto,
    pub hibernacao: u64,
}

pub fn montar(arvore: &Arvore, programas: &[Programa], agora: i64) -> Relatorio {
    let mut jogos = Vec::new();
    let mut outros = Vec::new();
    // Pastas que já se sabe de que grupo são. Valem para tudo que há dentro.
    let mut conhecidas: HashMap<Id, Grupo> = HashMap::new();
    for programa in programas {
        let Some(id) = localizar(arvore, &programa.pasta) else {
            continue;
        };
        let instalado = Instalado {
            id,
            chave: Some(programa.chave.clone()),
            nome: programa.nome.clone(),
            tamanho: arvore.no(id).tamanho,
            ultimo_uso: match programa.uso {
                Uso::Em(data) => Some(data),
                _ => None,
            },
            nunca_aberto: programa.uso == Uso::Nunca,
        };
        if programa.jogo {
            conhecidas.insert(id, Grupo::Jogos);
            jogos.push(instalado);
        } else {
            conhecidas.entry(id).or_insert(Grupo::Programas);
            outros.push(instalado);
        }
    }
    let sem_registro = jogos_sem_registro(arvore, &conhecidas);
    for &id in &sem_registro.instaladores {
        conhecidas.insert(id, Grupo::Jogos);
    }
    for id in sem_registro.jogos {
        conhecidas.insert(id, Grupo::Jogos);
        jogos.push(Instalado {
            id,
            chave: None,
            nome: arvore.no(id).nome.to_string_lossy().into_owned(),
            tamanho: arvore.no(id).tamanho,
            ultimo_uso: None,
            nunca_aberto: false,
        });
    }

    let mut recriavel = Vec::new();
    for lixo in lixo::detectar(arvore, agora) {
        // Instaladores têm um grupo só deles no relatório.
        if lixo.explicacao.tipo != TipoLixo::InstaladorAntigo {
            conhecidas.insert(lixo.id, Grupo::Recriavel);
            recriavel.push(lixo.id);
        }
    }

    let (partes, esquecidos, virtuais) = repartir(arvore, &conhecidas, agora);
    let (instaladores, mut downloads_parados) = olhar_downloads(arvore, agora);
    downloads_parados.retain(|id| !conhecidas.contains_key(id));
    // Um arquivo não pode aparecer em duas sugestões, nem contar duas vezes.
    let ja_sugerido = |id: Id| {
        arvore
            .com_ancestrais(id)
            .any(|id| instaladores.contains(&id) || downloads_parados.contains(&id))
    };
    let esquecidos = esquecidos
        .into_iter()
        .filter(|&id| !ja_sugerido(id))
        .collect();
    let hibernacao = localizar(arvore, &arvore.caminho(Arvore::RAIZ).join("hiberfil.sys"));

    let mut maiores = arvore.filhos_por_tamanho(Arvore::RAIZ);
    maiores.truncate(5);

    jogos.retain(|jogo| jogo.tamanho > 0);
    jogos.sort_by_key(|jogo| Reverse(jogo.tamanho));
    outros.retain(|programa| programa.tamanho >= GRANDE);
    outros.sort_by_key(|programa| Reverse(programa.tamanho));
    outros.truncate(8);
    Relatorio {
        tamanho: arvore.raiz().tamanho,
        arquivos: arvore.raiz().arquivos,
        partes,
        maiores: conjunto(arvore, maiores),
        jogos,
        programas: outros,
        instaladores: conjunto(arvore, instaladores),
        instaladores_de_jogos: conjunto(arvore, sem_registro.instaladores),
        downloads_parados: conjunto(arvore, downloads_parados),
        recriavel: conjunto(arvore, recriavel),
        esquecidos: conjunto(arvore, esquecidos),
        discos_virtuais: conjunto(arvore, virtuais),
        hibernacao: hibernacao.map_or(0, |id| arvore.no(id).tamanho),
    }
}

fn conjunto(arvore: &Arvore, mut ids: Vec<Id>) -> Conjunto {
    ids.retain(|&id| arvore.no(id).tamanho > 0);
    ids.sort_by_key(|&id| Reverse(arvore.no(id).tamanho));
    let tamanho = ids.iter().map(|&id| arvore.no(id).tamanho).sum();
    Conjunto { ids, tamanho }
}

/// Percorre a árvore uma vez. Cada pasta passa o grupo dela para o que há dentro.
/// Devolve as partes, os arquivos esquecidos e os discos virtuais.
fn repartir(
    arvore: &Arvore,
    conhecidas: &HashMap<Id, Grupo>,
    agora: i64,
) -> (Vec<Parte>, Vec<Id>, Vec<Id>) {
    let mut somas: HashMap<Grupo, u64> = HashMap::new();
    let (mut esquecidos, mut virtuais) = (Vec::new(), Vec::new());
    let raiz = protecao::partes(&arvore.caminho(Arvore::RAIZ));
    let nivel_da_raiz = raiz.len();
    // Para uma pasta escaneada de dentro de outra, como `C:\Windows\Temp`.
    let grupo_da_raiz = (1..=raiz.len()).find_map(|ate| pelo_caminho(&raiz[..ate]));
    let mut pendentes = vec![(Arvore::RAIZ, nivel_da_raiz, grupo_da_raiz)];
    while let Some((id, nivel, herdado)) = pendentes.pop() {
        let no = arvore.no(id);
        let conhecido = conhecidas.get(&id).copied();
        if no.tipo == Tipo::Pasta {
            let grupo = conhecido.or(herdado).or_else(|| {
                // As regras de caminho só falam dos três primeiros níveis.
                let do_caminho = (nivel <= 3)
                    .then(|| pelo_caminho(&protecao::partes(&arvore.caminho(id))))
                    .flatten();
                do_caminho.or_else(|| tem_git(arvore, id).then_some(Grupo::Projetos))
            });
            pendentes.extend(no.filhos.iter().map(|&filho| (filho, nivel + 1, grupo)));
            continue;
        }
        let extensao = extensao(&no.nome);
        let virtual_ = ["vhdx", "vdi", "vmdk"].contains(&extensao.as_str());
        let do_sistema = id != Arvore::RAIZ
            && nivel == 1
            && protecao::nivel(&arvore.caminho(id)) == Protecao::Bloqueado;
        let grupo = if virtual_ {
            if no.tamanho >= GRANDE {
                virtuais.push(id);
            }
            Grupo::DiscosVirtuais
        } else if do_sistema {
            Grupo::Windows
        } else if let Some(grupo) = conhecido.or(herdado) {
            grupo
        } else {
            if no.tamanho >= GRANDE && agora - no.ultima_modificacao() > 365 * DIA {
                esquecidos.push(id);
            }
            match categoria(&extensao) {
                "Vídeo" | "Imagem e 3D" => Grupo::Midia,
                "Documentos" | "Compactados" => Grupo::Documentos,
                _ => Grupo::Outros,
            }
        };
        *somas.entry(grupo).or_default() += no.tamanho;
    }
    let mut partes: Vec<Parte> = somas
        .into_iter()
        .filter(|&(_, tamanho)| tamanho > 0)
        .map(|(grupo, tamanho)| Parte { grupo, tamanho })
        .collect();
    partes.sort_by_key(|parte| Reverse(parte.tamanho));
    (partes, esquecidos, virtuais)
}

fn pelo_caminho(partes: &[String]) -> Option<Grupo> {
    let partes: Vec<&str> = partes.iter().map(String::as_str).collect();
    match partes.as_slice() {
        ["windows" | "recovery" | "boot" | "system volume information"] => Some(Grupo::Windows),
        ["program files" | "program files (x86)" | "programdata"] => Some(Grupo::Programas),
        ["users", _, "appdata"] => Some(Grupo::Programas),
        ["$recycle.bin"] => Some(Grupo::Lixeira),
        _ => None,
    }
}

fn tem_git(arvore: &Arvore, pasta: Id) -> bool {
    let filhos = &arvore.no(pasta).filhos;
    filhos.iter().any(|&filho| arvore.no(filho).nome == ".git")
}

/// Instaladores e o resto que está parado, olhando só o que está solto em Downloads.
fn olhar_downloads(arvore: &Arvore, agora: i64) -> (Vec<Id>, Vec<Id>) {
    let (mut instaladores, mut parados) = (Vec::new(), Vec::new());
    let downloads = arvore.ids().filter(|&id| {
        // Se a pessoa escanear só Downloads, ela é a raiz, e o nome da raiz é o caminho todo.
        let pode_ser = id == Arvore::RAIZ || arvore.no(id).nome.eq_ignore_ascii_case("downloads");
        pode_ser
            && arvore.no(id).tipo == Tipo::Pasta
            && matches!(
                protecao::partes(&arvore.caminho(id)).as_slice(),
                [usuarios, _, pasta] if usuarios == "users" && pasta == "downloads"
            )
    });
    for pasta in downloads {
        for &id in &arvore.no(pasta).filhos {
            let no = arvore.no(id);
            let dias = (agora - no.ultima_modificacao()) / DIA;
            let instalador = no.tipo == Tipo::Arquivo
                && ["exe", "msi", "msix", "iso"].contains(&extensao(&no.nome).as_str());
            if instalador && dias > 30 {
                instaladores.push(id);
            } else if !instalador && no.tipo != Tipo::Link && dias > 180 {
                parados.push(id);
            }
        }
    }
    (instaladores, parados)
}

#[derive(Default)]
struct SemRegistro {
    jogos: Vec<Id>,
    instaladores: Vec<Id>,
}

/// Jogos e instaladores de jogos que nenhuma loja informa. O sinal é um `.exe` na
/// entrada e mais da metade do espaço em pacotes de dados.
fn jogos_sem_registro(arvore: &Arvore, conhecidas: &HashMap<Id, Grupo>) -> SemRegistro {
    const DADOS_DE_JOGO: [&str; 11] = [
        "pak", "ucas", "utoc", "vpk", "wad", "assets", "bundle", "rpf", "forge", "pck", "bdt",
    ];
    const DADOS_DE_INSTALADOR: [&str; 4] = ["bin", "rar", "iso", "cab"];
    // Uma pasta com um jogo conhecido dentro, como a da Steam, não é ela mesma um jogo.
    let com_conhecidas: HashSet<Id> = conhecidas
        .keys()
        .flat_map(|&id| arvore.com_ancestrais(id))
        .collect();
    let mut achados = SemRegistro::default();
    let raiz = protecao::partes(&arvore.caminho(Arvore::RAIZ)).len();
    let mut pendentes = vec![(Arvore::RAIZ, raiz)];
    while let Some((id, nivel)) = pendentes.pop() {
        let no = arvore.no(id);
        if no.tipo != Tipo::Pasta || no.tamanho < GB || conhecidas.contains_key(&id) {
            continue;
        }
        // Em `Program Files` e `AppData` há programas demais para adivinhar.
        let partes = protecao::partes(&arvore.caminho(id));
        if protecao::do_sistema(&partes) || partes.iter().any(|nome| nome == "appdata") {
            continue;
        }
        let nomes_exe: Vec<String> = no
            .filhos
            .iter()
            .map(|&filho| arvore.no(filho))
            .filter(|filho| filho.tipo == Tipo::Arquivo && extensao(&filho.nome) == "exe")
            .map(|filho| filho.nome.to_string_lossy().to_lowercase())
            .collect();
        let maioria = |extensoes: &[&str]| {
            let soma: u64 = arvore
                .ids_dentro(id)
                .map(|id| arvore.no(id))
                .filter(|no| no.tipo == Tipo::Arquivo)
                .filter(|no| extensoes.contains(&extensao(&no.nome).as_str()))
                .map(|no| no.tamanho)
                .sum();
            soma * 2 > no.tamanho
        };
        let candidata = nivel > 0 && !com_conhecidas.contains(&id);
        if candidata && !nomes_exe.is_empty() && maioria(&DADOS_DE_JOGO) {
            // Em `Elden Ring\Game`, o nome do jogo está na pasta de fora.
            let dentro_do_jogo = partes.last().is_some_and(|nome| nome == "game");
            let pai = no.pai.filter(|&pai| dentro_do_jogo && pai != Arvore::RAIZ);
            achados.jogos.push(pai.unwrap_or(id));
        } else if candidata
            && nomes_exe.iter().any(|nome| nome.starts_with("setup"))
            && maioria(&DADOS_DE_INSTALADOR)
        {
            achados.instaladores.push(id);
        } else if nivel < 4 {
            pendentes.extend(no.filhos.iter().map(|&filho| (filho, nivel + 1)));
        }
    }
    achados
}

/// Acha na árvore uma pasta pelo caminho, sem diferenciar maiúsculas, como o Windows.
fn localizar(arvore: &Arvore, caminho: &Path) -> Option<Id> {
    let raiz = arvore.caminho(Arvore::RAIZ);
    if letra(&raiz) != letra(caminho) {
        return None;
    }
    let partes = protecao::partes(caminho);
    let resto = partes.strip_prefix(protecao::partes(&raiz).as_slice())?;
    resto.iter().try_fold(Arvore::RAIZ, |pasta, nome| {
        let mut filhos = arvore.no(pasta).filhos.iter().copied();
        filhos.find(|&id| arvore.no(id).nome.to_string_lossy().to_lowercase() == *nome)
    })
}

fn letra(caminho: &Path) -> Option<char> {
    let texto = caminho.to_string_lossy();
    let letra = texto.trim_start_matches(r"\\?\").chars().next()?;
    Some(letra.to_ascii_lowercase())
}
