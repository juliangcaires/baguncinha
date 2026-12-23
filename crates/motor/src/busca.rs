//! Entende o texto da busca, como `size>1gb ext:mp4 age>6mo relatorio`.
//! Todas as partes precisam valer ao mesmo tempo.

use crate::agregacao::{extensao, DIA};
use crate::arvore::{No, Tipo};

#[derive(Debug, Default, PartialEq)]
pub struct Filtro {
    /// Em minúsculas; o nome precisa conter todos.
    textos: Vec<String>,
    /// Basta uma: `ext:mp4,mkv`.
    extensoes: Vec<String>,
    tamanhos: Vec<Comparacao>,
    /// Em segundos.
    idades: Vec<Comparacao>,
}

#[derive(Debug, PartialEq)]
enum Comparacao {
    Maior(f64),
    Menor(f64),
}

impl Comparacao {
    fn vale(&self, valor: f64) -> bool {
        match self {
            Comparacao::Maior(limite) => valor > *limite,
            Comparacao::Menor(limite) => valor < *limite,
        }
    }
}

impl Filtro {
    /// O erro é um texto pronto para mostrar embaixo da busca.
    pub fn ler(busca: &str) -> Result<Self, String> {
        let mut filtro = Self::default();
        for parte in busca.to_lowercase().split_whitespace() {
            if let Some(lista) = parte.strip_prefix("ext:") {
                let extensoes = lista.split(',').map(|ext| ext.trim_start_matches('.'));
                filtro
                    .extensoes
                    .extend(extensoes.filter(|ext| !ext.is_empty()).map(str::to_string));
                if filtro.extensoes.is_empty() {
                    return Err("Falta a extensão. Exemplo: ext:mp4".into());
                }
            } else if let Some(resto) = sem_prefixo(parte, &["size", "tamanho"]) {
                let comparacao =
                    comparar(resto, bytes).ok_or("Não entendi o tamanho. Exemplo: size>1gb")?;
                filtro.tamanhos.push(comparacao);
            } else if let Some(resto) = sem_prefixo(parte, &["age", "idade"]) {
                let comparacao = comparar(resto, segundos)
                    .ok_or("Não entendi a idade. Exemplo: age>6mo (d, w, mo ou y)")?;
                filtro.idades.push(comparacao);
            } else {
                filtro.textos.push(parte.to_string());
            }
        }
        Ok(filtro)
    }

    pub fn aceita(&self, no: &No, agora: i64) -> bool {
        // As contas baratas vêm antes; comparar texto é o que mais custa.
        let idade = (agora - no.ultima_modificacao()) as f64;
        self.tamanhos.iter().all(|c| c.vale(no.tamanho as f64))
            && self.idades.iter().all(|c| c.vale(idade))
            && (self.extensoes.is_empty()
                || no.tipo == Tipo::Arquivo && self.extensoes.contains(&extensao(&no.nome)))
            && (self.textos.is_empty() || {
                let nome = no.nome.to_string_lossy().to_lowercase();
                self.textos.iter().all(|texto| nome.contains(texto))
            })
    }
}

/// Só reconhece o filtro se vier `>` ou `<` depois do nome: "size.txt" é busca comum.
fn sem_prefixo<'a>(parte: &'a str, nomes: &[&str]) -> Option<&'a str> {
    nomes
        .iter()
        .find_map(|nome| parte.strip_prefix(nome))
        .filter(|resto| resto.starts_with(['>', '<']))
}

/// Lê `>1gb`. `converter` transforma número e unidade no valor final.
fn comparar(texto: &str, converter: fn(f64, &str) -> Option<f64>) -> Option<Comparacao> {
    let maior = texto.starts_with('>');
    let valor = texto[1..].trim_start_matches('=');
    let fim_do_numero = valor
        .find(|letra: char| !letra.is_ascii_digit() && letra != '.' && letra != ',')
        .unwrap_or(valor.len());
    let (numero, unidade) = valor.split_at(fim_do_numero);
    let numero: f64 = numero.replace(',', ".").parse().ok()?;
    let valor = converter(numero, unidade)?;
    Some(if maior {
        Comparacao::Maior(valor)
    } else {
        Comparacao::Menor(valor)
    })
}

fn bytes(numero: f64, unidade: &str) -> Option<f64> {
    let potencia = match unidade {
        "" | "b" => 0,
        "k" | "kb" => 1,
        "m" | "mb" => 2,
        "g" | "gb" => 3,
        "t" | "tb" => 4,
        _ => return None,
    };
    Some(numero * 1024f64.powi(potencia))
}

fn segundos(numero: f64, unidade: &str) -> Option<f64> {
    let dias = match unidade {
        "d" => 1.0,
        "w" | "sem" => 7.0,
        "mo" | "m" => 30.0,
        "y" | "a" => 365.0,
        _ => return None,
    };
    Some(numero * dias * DIA as f64)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_todos_os_filtros() {
        let filtro = Filtro::ler("Size>1,5GB age<6mo ext:.MP4,mkv Praia").unwrap();
        assert_eq!(filtro.tamanhos, [Comparacao::Maior(1.5 * 1024f64.powi(3))]);
        assert_eq!(filtro.idades, [Comparacao::Menor(180.0 * DIA as f64)]);
        assert_eq!(filtro.extensoes, ["mp4", "mkv"]);
        assert_eq!(filtro.textos, ["praia"]);
    }

    #[test]
    fn explica_filtro_errado() {
        for errado in ["size>", "size>1xx", "age>3", "ext:", "tamanho<gb"] {
            assert!(Filtro::ler(errado).is_err(), "{errado}");
        }
        assert_eq!(Filtro::ler("size.txt").unwrap().textos, ["size.txt"]);
        assert_eq!(Filtro::ler("  ").unwrap(), Filtro::default());
    }
}
