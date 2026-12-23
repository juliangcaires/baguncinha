//! Resumos calculados a partir da árvore já escaneada. Nada aqui lê o disco.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;

use serde::Serialize;

use crate::arvore::{Arvore, Id, No, Tipo};

/// Os `quantidade` maiores arquivos, do maior para o menor.
pub fn maiores_arquivos(arvore: &Arvore, quantidade: usize) -> Vec<Id> {
    maiores(arvore, quantidade, Tipo::Arquivo)
}

/// As maiores pastas de todos os níveis. Uma pasta e a que está dentro dela podem aparecer juntas.
pub fn maiores_pastas(arvore: &Arvore, quantidade: usize) -> Vec<Id> {
    maiores(arvore, quantidade, Tipo::Pasta)
}

fn maiores(arvore: &Arvore, quantidade: usize, tipo: Tipo) -> Vec<Id> {
    let mut ids: Vec<Id> = arvore
        .ids()
        .filter(|&id| id != Arvore::RAIZ && arvore.no(id).tipo == tipo)
        .collect();
    ids.sort_unstable_by_key(|&id| Reverse(arvore.no(id).tamanho));
    ids.truncate(quantidade);
    ids
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fatia {
    pub nome: String,
    pub tamanho: u64,
    pub arquivos: u64,
}

/// Espaço por extensão (`mp4`, `zip`...). Arquivos sem extensão ficam com nome vazio.
pub fn por_extensao(arvore: &Arvore) -> Vec<Fatia> {
    agrupar(arvore, |no| extensao(&no.nome))
}

/// Espaço por categoria, como na rosca da tela Resumo.
pub fn por_categoria(arvore: &Arvore) -> Vec<Fatia> {
    agrupar(arvore, |no| categoria(&extensao(&no.nome)).to_string())
}

fn agrupar(arvore: &Arvore, chave: impl Fn(&No) -> String) -> Vec<Fatia> {
    let mut grupos: HashMap<String, (u64, u64)> = HashMap::new();
    for (_, no) in arvore.arquivos() {
        let (tamanho, arquivos) = grupos.entry(chave(no)).or_default();
        *tamanho += no.tamanho;
        *arquivos += 1;
    }
    let mut fatias: Vec<Fatia> = grupos
        .into_iter()
        .map(|(nome, (tamanho, arquivos))| Fatia {
            nome,
            tamanho,
            arquivos,
        })
        .collect();
    // O nome desempata, para a ordem ser sempre a mesma.
    fatias.sort_by(|a, b| b.tamanho.cmp(&a.tamanho).then(a.nome.cmp(&b.nome)));
    fatias
}

/// Extensão em minúsculas, sem o ponto.
pub fn extensao(nome: &OsStr) -> String {
    Path::new(nome)
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn categoria(extensao: &str) -> &'static str {
    match extensao {
        "exe" | "msi" | "msix" | "appx" | "apk" | "aab" | "iso" | "pak" | "ucas" | "utoc"
        | "vpk" | "wad" | "jar" => "Jogos e apps",
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" => "Vídeo",
        "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" | "tsx" | "jsx" | "map" | "css" | "scss"
        | "html" | "json" | "cs" | "rs" | "py" | "pyc" | "java" | "kt" | "go" | "c" | "h"
        | "cpp" | "hpp" | "node" | "wasm" | "nupkg" | "whl" | "rlib" | "pdb" | "lib" | "pack"
        | "sql" | "xml" | "yml" | "yaml" | "toml" | "sh" | "ps1" => "Código e pacotes",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "svg" | "bmp" | "tif" | "tiff"
        | "psd" | "ai" | "cr2" | "cr3" | "nef" | "arw" | "heic" | "blend" | "fbx" | "obj"
        | "glb" | "gltf" | "stl" => "Imagem e 3D",
        "dll" | "sys" | "cab" | "mui" | "etl" | "dmp" => "Sistema",
        "zip" | "rar" | "7z" | "gz" | "tgz" | "tar" | "bz2" | "xz" | "zst" => "Compactados",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv"
        | "epub" | "odt" => "Documentos",
        _ => "Outros",
    }
}

pub(crate) const DIA: i64 = 24 * 60 * 60;

/// Nome da faixa e idade máxima em dias. A última pega todo o resto.
const FAIXAS: [(&str, i64); 5] = [
    ("Até 30 dias", 30),
    ("1 a 6 meses", 180),
    ("6 a 12 meses", 365),
    ("1 a 2 anos", 730),
    ("Mais de 2 anos", i64::MAX),
];

/// Espaço por idade, pela última modificação. `agora` vem de fora para dar para testar.
pub fn por_idade(arvore: &Arvore, agora: i64) -> Vec<Fatia> {
    let mut fatias = FAIXAS.map(|(nome, _)| Fatia {
        nome: nome.to_string(),
        tamanho: 0,
        arquivos: 0,
    });
    for (_, no) in arvore.arquivos() {
        let dias = (agora - no.ultima_modificacao()) / DIA;
        let faixa = FAIXAS
            .iter()
            .position(|&(_, maximo)| dias <= maximo)
            .unwrap_or(FAIXAS.len() - 1);
        fatias[faixa].tamanho += no.tamanho;
        fatias[faixa].arquivos += 1;
    }
    fatias.to_vec()
}

/// Pastas e arquivos que viram blocos no mapa. Começa pelos itens de `base` e abre as
/// pastas que sozinhas passam de um terço do total, para o mapa não virar um bloco só.
/// Devolve os blocos do maior para o menor e quanto ficou de fora.
pub fn mapa(arvore: &Arvore, base: Id, quantidade: usize) -> (Vec<Id>, u64) {
    let total = arvore.no(base).tamanho;
    let mut blocos = arvore.filhos_por_tamanho(base);
    while let Some(&maior) = blocos.first() {
        let no = arvore.no(maior);
        if no.filhos.len() < 2 || no.tamanho * 3 <= total || blocos.len() >= quantidade * 2 {
            break;
        }
        blocos.remove(0);
        blocos.extend(&no.filhos);
        blocos.sort_by_key(|&id| Reverse(arvore.no(id).tamanho));
    }
    blocos.truncate(quantidade);
    blocos.retain(|&id| arvore.no(id).tamanho > 0);
    let mostrado: u64 = blocos.iter().map(|&id| arvore.no(id).tamanho).sum();
    (blocos, total.saturating_sub(mostrado))
}
