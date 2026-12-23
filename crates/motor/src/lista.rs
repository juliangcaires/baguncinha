//! Monta as linhas do Explorador. A árvore vira uma lista plana, e a interface pede só
//! o trecho que está na tela.

use std::cmp::Reverse;
use std::collections::HashSet;

use serde::Deserialize;

use crate::arvore::{Arvore, Id};
use crate::busca::Filtro;

/// Acima disso a barra de rolagem do navegador perde a precisão.
pub const MAXIMO: usize = 500_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Campo {
    Tamanho,
    Nome,
    Modificado,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Consulta {
    pub pasta: Id,
    /// Pastas abertas na própria lista.
    pub expandidas: HashSet<Id>,
    pub campo: Campo,
    pub crescente: bool,
    /// Com texto aqui, a lista mostra tudo que combina, de todos os níveis.
    pub busca: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linha {
    pub id: Id,
    /// Quantos níveis abaixo da pasta aberta, para o recuo.
    pub nivel: u32,
}

pub fn montar(arvore: &Arvore, consulta: &Consulta, agora: i64) -> Result<Vec<Linha>, String> {
    if !arvore.existe(consulta.pasta) {
        return Err("Esta pasta não está mais aqui".into());
    }
    if !consulta.busca.trim().is_empty() {
        let filtro = Filtro::ler(&consulta.busca)?;
        let mut ids: Vec<Id> = arvore
            .ids_dentro(consulta.pasta)
            .filter(|&id| id != consulta.pasta && filtro.aceita(arvore.no(id), agora))
            .collect();
        ordenar(arvore, &mut ids, consulta);
        ids.truncate(MAXIMO);
        return Ok(ids.into_iter().map(|id| Linha { id, nivel: 0 }).collect());
    }

    let mut linhas = Vec::new();
    // Pilha: os itens entram ao contrário para saírem na ordem certa.
    let mut pendentes = vec![(consulta.pasta, 0)];
    while let Some((id, nivel)) = pendentes.pop() {
        if id != consulta.pasta {
            linhas.push(Linha {
                id,
                nivel: nivel - 1,
            });
            if linhas.len() == MAXIMO {
                break;
            }
        }
        if id == consulta.pasta || consulta.expandidas.contains(&id) {
            let mut filhos = arvore.no(id).filhos.clone();
            ordenar(arvore, &mut filhos, consulta);
            pendentes.extend(filhos.into_iter().rev().map(|filho| (filho, nivel + 1)));
        }
    }
    Ok(linhas)
}

fn ordenar(arvore: &Arvore, ids: &mut [Id], consulta: &Consulta) {
    match (consulta.campo, consulta.crescente) {
        (Campo::Tamanho, true) => ids.sort_by_key(|&id| arvore.no(id).tamanho),
        (Campo::Tamanho, false) => ids.sort_by_key(|&id| Reverse(arvore.no(id).tamanho)),
        (Campo::Modificado, true) => ids.sort_by_key(|&id| arvore.no(id).ultima_modificacao()),
        (Campo::Modificado, false) => {
            ids.sort_by_key(|&id| Reverse(arvore.no(id).ultima_modificacao()))
        }
        (Campo::Nome, crescente) => {
            ids.sort_by_cached_key(|&id| arvore.no(id).nome.to_string_lossy().to_lowercase());
            if !crescente {
                ids.reverse();
            }
        }
    }
}
