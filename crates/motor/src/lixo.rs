//! Encontra o que dá para limpar sem perder trabalho: pastas que ferramentas recriam,
//! instaladores velhos e arquivos temporários.
//!
//! Só o nome não basta: `bin` e `dist` também são nomes de pastas com trabalho de verdade.
//! Por isso cada regra exige um arquivo vizinho que prove de onde a pasta veio, e na
//! dúvida a pasta fica de fora.

use serde::{Deserialize, Serialize};

use crate::agregacao::{extensao, DIA};
use crate::arvore::{Arvore, Id, No, Tipo};
use crate::protecao;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TipoLixo {
    Dependencias,
    CacheDeBuild,
    SaidaDeCompilacao,
    InstaladorAntigo,
    Temporario,
}

/// Textos que a interface mostra: um rótulo curto e o que acontece depois de apagar.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Explicacao {
    pub tipo: TipoLixo,
    pub rotulo: &'static str,
    pub como_volta: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lixo {
    pub id: Id,
    pub nome: String,
    #[serde(flatten)]
    pub explicacao: Explicacao,
    pub tamanho: u64,
    pub arquivos: u64,
}

struct Regra {
    nome: &'static str,
    /// Basta um destes na mesma pasta. `*.csproj` compara só o final. Vazio = não exige.
    vizinhos: &'static [&'static str],
    explicacao: Explicacao,
}

const fn regra(
    nome: &'static str,
    vizinhos: &'static [&'static str],
    explicacao: Explicacao,
) -> Regra {
    Regra {
        nome,
        vizinhos,
        explicacao,
    }
}

const fn explicar(tipo: TipoLixo, rotulo: &'static str, como_volta: &'static str) -> Explicacao {
    Explicacao {
        tipo,
        rotulo,
        como_volta,
    }
}

use TipoLixo::{CacheDeBuild, Dependencias, InstaladorAntigo, SaidaDeCompilacao, Temporario};

const NPM: &[&str] = &["package.json"];
const DOTNET: &[&str] = &["*.csproj", "*.fsproj", "*.vbproj"];
const GRADLE: &[&str] = &["build.gradle", "build.gradle.kts"];

const PACOTES: Explicacao = explicar(
    Dependencias,
    "Recriável com npm install",
    "O comando npm install recria esta pasta.",
);
const SAIDA_DOTNET: Explicacao = explicar(
    SaidaDeCompilacao,
    "Saída de compilação",
    "O próximo dotnet build recria esta pasta.",
);
const SAIDA: Explicacao = explicar(
    SaidaDeCompilacao,
    "Saída de compilação",
    "O próximo build recria esta pasta.",
);
const CACHE: Explicacao = explicar(
    CacheDeBuild,
    "Cache de build",
    "O próximo build recria esta pasta.",
);
const CACHE_PYTHON: Explicacao = explicar(
    CacheDeBuild,
    "Cache do Python",
    "O Python recria esta pasta quando precisar.",
);
const CACHE_GLOBAL: Explicacao = explicar(
    CacheDeBuild,
    "Cache de pacotes",
    "Os pacotes são baixados de novo quando um projeto precisar.",
);
const INSTALADOR: Explicacao = explicar(
    InstaladorAntigo,
    "Instalador antigo",
    "Está em Downloads há mais de 1 ano. Se precisar, baixe de novo.",
);
const TEMPORARIO: Explicacao = explicar(
    Temporario,
    "Arquivo temporário",
    "Está na pasta temporária e não muda há mais de 7 dias.",
);

const REGRAS: &[Regra] = &[
    regra("node_modules", NPM, PACOTES),
    regra("bin", DOTNET, SAIDA_DOTNET),
    regra("obj", DOTNET, SAIDA_DOTNET),
    regra("target", &["Cargo.toml"], SAIDA),
    regra("build", GRADLE, SAIDA),
    regra("dist", NPM, SAIDA),
    regra(".next", NPM, CACHE),
    regra(".nuxt", NPM, CACHE),
    regra(".svelte-kit", NPM, CACHE),
    regra(".angular", NPM, CACHE),
    regra(".turbo", NPM, CACHE),
    regra(".parcel-cache", NPM, CACHE),
    regra("__pycache__", &[], CACHE_PYTHON),
    regra(".pytest_cache", &[], CACHE_PYTHON),
    regra(".mypy_cache", &[], CACHE_PYTHON),
    regra(".ruff_cache", &[], CACHE_PYTHON),
];

/// Caches globais de ferramentas, reconhecidos pelo final do caminho.
const CACHES_GLOBAIS: &[&[&str]] = &[
    &["appdata", "local", "npm-cache"],
    &["appdata", "local", "yarn", "cache"],
    &["appdata", "local", "pip", "cache"],
    &[".nuget", "packages"],
];
const PASTA_TEMPORARIA: &[&str] = &["appdata", "local", "temp"];
const EXTENSOES_DE_INSTALADOR: [&str; 4] = ["exe", "msi", "msix", "iso"];

/// Lista o lixo do maior para o menor. Não entra em pasta já reconhecida: um
/// `node_modules` dentro de outro já está somado no de fora.
pub fn detectar(arvore: &Arvore, agora: i64) -> Vec<Lixo> {
    let mut achados = Vec::new();
    // Pilha própria em vez de recursão: árvores muito fundas não estouram a memória.
    let raiz = protecao::partes(&arvore.caminho(Arvore::RAIZ));
    let mut pendentes = vec![(Arvore::RAIZ, raiz)];
    while let Some((pai, partes)) = pendentes.pop() {
        if protecao::do_sistema(&partes) {
            continue;
        }
        for &filho in &arvore.no(pai).filhos {
            let no = arvore.no(filho);
            if let Some(explicacao) = classificar_em(arvore, pai, &partes, no, agora) {
                achados.push(Lixo {
                    id: filho,
                    nome: no.nome.to_string_lossy().into_owned(),
                    explicacao,
                    tamanho: no.tamanho,
                    arquivos: no.arquivos.max(1),
                });
            } else if no.tipo == Tipo::Pasta {
                let mut partes_filho = partes.clone();
                partes_filho.push(no.nome.to_string_lossy().to_lowercase());
                pendentes.push((filho, partes_filho));
            }
        }
    }
    achados.sort_by_key(|lixo| std::cmp::Reverse(lixo.tamanho));
    achados
}

/// Responde sobre um item só, para a lista e os detalhes.
pub fn classificar(arvore: &Arvore, id: Id, agora: i64) -> Option<Explicacao> {
    let pai = arvore.no(id).pai?;
    let partes = protecao::partes(&arvore.caminho(pai));
    if protecao::do_sistema(&partes) {
        return None;
    }
    classificar_em(arvore, pai, &partes, arvore.no(id), agora)
}

/// `partes` são os nomes das pastas até `pai`, em minúsculas.
fn classificar_em(
    arvore: &Arvore,
    pai: Id,
    partes: &[String],
    no: &No,
    agora: i64,
) -> Option<Explicacao> {
    let dias = (agora - no.ultima_modificacao()) / DIA;
    if no.tipo != Tipo::Link && dias > 7 && termina_com(partes, PASTA_TEMPORARIA) {
        return Some(TEMPORARIO);
    }
    match no.tipo {
        Tipo::Link => None,
        Tipo::Arquivo => {
            let instalador = dias > 365
                && partes.last().is_some_and(|pasta| pasta == "downloads")
                && EXTENSOES_DE_INSTALADOR.contains(&extensao(&no.nome).as_str());
            instalador.then_some(INSTALADOR)
        }
        Tipo::Pasta => classificar_pasta(arvore, pai, partes, no),
    }
}

fn classificar_pasta(arvore: &Arvore, pai: Id, partes: &[String], no: &No) -> Option<Explicacao> {
    let nome = no.nome.to_string_lossy().to_lowercase();
    let cache_global = CACHES_GLOBAIS.iter().any(|caminho| {
        let (ultima, anteriores) = caminho.split_last().unwrap();
        nome == *ultima && termina_com(partes, anteriores)
    });
    if cache_global {
        return Some(CACHE_GLOBAL);
    }
    if partes.iter().any(|parte| pertence_a_programa(parte)) {
        return None;
    }
    REGRAS
        .iter()
        .find(|regra| regra.nome == nome && tem_vizinho(arvore, pai, regra.vizinhos))
        .map(|regra| regra.explicacao)
}

/// Programas instalados também têm `node_modules` (extensões em `.vscode`, apps em
/// `AppData`), e apagar ali quebra o programa. Pastas que começam com ponto entram na regra.
pub(crate) fn pertence_a_programa(pasta: &str) -> bool {
    pasta.starts_with('.') || pasta == "appdata" || pasta == "node_modules"
}

fn termina_com(partes: &[String], final_do_caminho: &[&str]) -> bool {
    partes.len() >= final_do_caminho.len()
        && partes[partes.len() - final_do_caminho.len()..]
            .iter()
            .eq(final_do_caminho)
}

fn tem_vizinho(arvore: &Arvore, pasta: Id, vizinhos: &[&str]) -> bool {
    if vizinhos.is_empty() {
        return true;
    }
    arvore.no(pasta).filhos.iter().any(|&id| {
        let no = arvore.no(id);
        let nome = no.nome.to_string_lossy().to_lowercase();
        no.tipo == Tipo::Arquivo
            && vizinhos
                .iter()
                .any(|vizinho| match vizinho.strip_prefix('*') {
                    Some(final_do_nome) => nome.ends_with(final_do_nome),
                    None => nome == vizinho.to_lowercase(),
                })
    })
}

pub fn total(lixos: &[Lixo]) -> u64 {
    lixos.iter().map(|lixo| lixo.tamanho).sum()
}
