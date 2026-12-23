//! Encontra arquivos com conteúdo idêntico em três passos, do mais barato ao mais caro:
//! mesmo tamanho, mesma amostra (começo, meio e fim) e, só então, mesmo conteúdo inteiro.

use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::Hash;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;

use crate::arvore::{para_leitura, Arvore, Id, Tipo};
use crate::lixo;
use crate::protecao;
use crate::scan::segundos;

#[derive(Debug, Clone)]
pub struct Candidato {
    pub id: Id,
    pub caminho: PathBuf,
    pub tamanho: u64,
}

#[derive(Debug, Clone)]
pub struct Copia {
    pub id: Id,
    /// Quando esta cópia apareceu no disco, em segundos desde 1970.
    pub criado: i64,
}

#[derive(Debug, Clone)]
pub struct Grupo {
    /// Tamanho de cada cópia.
    pub tamanho: u64,
    /// Da mais antiga para a mais nova. A primeira é a sugerida para ficar.
    pub copias: Vec<Copia>,
}

impl Grupo {
    pub fn desperdicio(&self) -> u64 {
        self.tamanho * (self.copias.len() as u64 - 1)
    }
}

/// Separa os arquivos que vale a pena comparar. Ficam de fora os do sistema, os de
/// programas e os de pastas recriáveis: ali as cópias são normais e apagar uma quebra algo.
pub fn candidatos(arvore: &Arvore, tamanho_minimo: u64, agora: i64) -> Vec<Candidato> {
    let mut lista = Vec::new();
    let mut pendentes = vec![Arvore::RAIZ];
    while let Some(id) = pendentes.pop() {
        let no = arvore.no(id);
        match no.tipo {
            Tipo::Arquivo if no.tamanho >= tamanho_minimo.max(1) => lista.push(Candidato {
                id,
                caminho: arvore.caminho(id),
                tamanho: no.tamanho,
            }),
            Tipo::Pasta => {
                let partes = protecao::partes(&arvore.caminho(id));
                let fora = protecao::do_sistema(&partes)
                    || partes
                        .last()
                        .is_some_and(|nome| lixo::pertence_a_programa(nome))
                    || lixo::classificar(arvore, id, agora).is_some();
                if !fora {
                    pendentes.extend(&no.filhos);
                }
            }
            _ => {}
        }
    }
    lista
}

/// `ao_progresso` recebe quantos bytes já foram comparados e o total previsto.
/// Se `cancelado` virar verdadeiro no meio, a lista volta vazia.
pub fn procurar(
    candidatos: Vec<Candidato>,
    cancelado: &AtomicBool,
    ao_progresso: impl Fn(u64, u64) + Sync,
) -> Vec<Grupo> {
    let por_tamanho = agrupar(candidatos.into_iter().map(|c| (c.tamanho, c)));

    let amostras = calcular(por_tamanho, |c| amostra(c, cancelado));
    let por_amostra = agrupar(amostras.into_iter().map(|(hash, c)| ((c.tamanho, hash), c)));

    let total: u64 = por_amostra.iter().flatten().map(|c| c.tamanho).sum();
    let feito = AtomicU64::new(0);
    let completos = calcular(por_amostra, |c| {
        hash_completo(&c.caminho, cancelado, |lidos| {
            ao_progresso(feito.fetch_add(lidos, Relaxed) + lidos, total)
        })
    });
    let por_conteudo = agrupar(
        completos
            .into_iter()
            .map(|(hash, c)| ((c.tamanho, hash), c)),
    );
    if cancelado.load(Relaxed) {
        return Vec::new();
    }

    let mut grupos: Vec<Grupo> = por_conteudo
        .into_iter()
        .map(montar_grupo)
        .filter(|grupo| grupo.copias.len() > 1)
        .collect();
    grupos.sort_by_key(|grupo| std::cmp::Reverse(grupo.desperdicio()));
    grupos
}

/// Junta por chave e descarta quem ficou sozinho.
fn agrupar<C: Hash + Eq>(itens: impl Iterator<Item = (C, Candidato)>) -> Vec<Vec<Candidato>> {
    let mut grupos: HashMap<C, Vec<Candidato>> = HashMap::new();
    for (chave, candidato) in itens {
        grupos.entry(chave).or_default().push(candidato);
    }
    grupos.into_values().filter(|g| g.len() > 1).collect()
}

/// Calcula os hashes em paralelo. Arquivo que não dá para ler fica de fora.
fn calcular(
    grupos: Vec<Vec<Candidato>>,
    hash: impl Fn(&Candidato) -> io::Result<blake3::Hash> + Sync,
) -> Vec<(blake3::Hash, Candidato)> {
    grupos
        .into_par_iter()
        .flatten()
        .filter_map(|candidato| Some((hash(&candidato).ok()?, candidato)))
        .collect()
}

const BLOCO: u64 = 16 * 1024;

fn amostra(candidato: &Candidato, cancelado: &AtomicBool) -> io::Result<blake3::Hash> {
    parar_se(cancelado)?;
    let caminho = para_leitura(&candidato.caminho);
    if so_na_nuvem(&fs::metadata(&caminho)?) {
        return Err(io::Error::other("ler baixaria o arquivo da nuvem"));
    }
    let mut arquivo = File::open(caminho)?;
    let mut hasher = blake3::Hasher::new();
    for inicio in [
        0,
        candidato.tamanho / 2,
        candidato.tamanho.saturating_sub(BLOCO),
    ] {
        arquivo.seek(SeekFrom::Start(inicio))?;
        io::copy(&mut (&mut arquivo).take(BLOCO), &mut hasher)?;
    }
    Ok(hasher.finalize())
}

fn hash_completo(
    caminho: &Path,
    cancelado: &AtomicBool,
    ao_ler: impl Fn(u64),
) -> io::Result<blake3::Hash> {
    let mut arquivo = File::open(para_leitura(caminho))?;
    let mut hasher = blake3::Hasher::new();
    let mut pedaco = vec![0; 1024 * 1024];
    loop {
        parar_se(cancelado)?;
        let lidos = arquivo.read(&mut pedaco)?;
        if lidos == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&pedaco[..lidos]);
        ao_ler(lidos as u64);
    }
}

fn parar_se(cancelado: &AtomicBool) -> io::Result<()> {
    if cancelado.load(Relaxed) {
        return Err(io::Error::other("cancelado"));
    }
    Ok(())
}

/// Dois nomes para o mesmo arquivo (hardlink) não desperdiçam espaço: só um entra.
fn montar_grupo(candidatos: Vec<Candidato>) -> Grupo {
    let tamanho = candidatos[0].tamanho;
    let mut arquivos = Vec::new();
    let mut copias = Vec::new();
    for candidato in candidatos {
        let caminho = para_leitura(&candidato.caminho);
        let Ok(arquivo) = same_file::Handle::from_path(&caminho) else {
            continue;
        };
        if arquivos.contains(&arquivo) {
            continue;
        }
        arquivos.push(arquivo);
        let criado = fs::metadata(&caminho)
            .and_then(|dados| dados.created().or_else(|_| dados.modified()))
            .unwrap_or(UNIX_EPOCH);
        copias.push(Copia {
            id: candidato.id,
            criado: segundos(criado),
        });
    }
    copias.sort_by_key(|copia| (copia.criado, copia.id));
    Grupo { tamanho, copias }
}

/// Arquivos do OneDrive que ainda não foram baixados. Lê-los faria o download.
#[cfg(windows)]
fn so_na_nuvem(dados: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const BAIXA_AO_ABRIR: u32 = 0x4_0000;
    const BAIXA_AO_LER: u32 = 0x40_0000;
    dados.file_attributes() & (OFFLINE | BAIXA_AO_ABRIR | BAIXA_AO_LER) != 0
}

#[cfg(not(windows))]
fn so_na_nuvem(_dados: &fs::Metadata) -> bool {
    false
}
