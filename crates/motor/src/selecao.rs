//! O que a pessoa marcou para limpar. Marcar uma pasta já inclui tudo que há nela,
//! então um item nunca é contado duas vezes.

use std::collections::HashSet;

use serde::Serialize;

use crate::arvore::{Arvore, Id, Tipo};
use crate::protecao::{self, Protecao};

#[derive(Debug, Default)]
pub struct Selecao {
    marcados: HashSet<Id>,
    /// Itens protegidos que a pessoa liberou digitando o nome.
    liberados: HashSet<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Marca {
    Nenhuma,
    Direta,
    /// Uma pasta acima está marcada.
    Herdada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Total {
    pub itens: usize,
    pub arquivos: u64,
    pub tamanho: u64,
}

impl Selecao {
    /// Ignora em silêncio o que não pode ser marcado: "selecionar tudo" passa por aqui.
    pub fn marcar(&mut self, arvore: &Arvore, ids: impl IntoIterator<Item = Id>) {
        for id in ids {
            if self.pode_marcar(arvore, id) {
                self.marcados.insert(id);
            }
        }
        let repetidos: Vec<Id> = self
            .marcados
            .iter()
            .copied()
            .filter(|&id| self.marca(arvore, id) == Marca::Herdada)
            .collect();
        for id in repetidos {
            self.marcados.remove(&id);
        }
    }

    pub fn desmarcar(&mut self, ids: impl IntoIterator<Item = Id>) {
        for id in ids {
            self.marcados.remove(&id);
        }
    }

    pub fn desmarcar_tudo(&mut self) {
        self.marcados.clear();
    }

    pub fn pode_marcar(&self, arvore: &Arvore, id: Id) -> bool {
        id != Arvore::RAIZ
            && arvore.existe(id)
            && arvore.no(id).tipo != Tipo::Link
            && match protecao::nivel(&arvore.caminho(id)) {
                Protecao::Livre => true,
                Protecao::Protegido => self.liberados.contains(&id),
                Protecao::Bloqueado => false,
            }
    }

    /// Só libera se `digitado` for exatamente o nome do item.
    pub fn liberar(&mut self, arvore: &Arvore, id: Id, digitado: &str) -> Result<(), String> {
        if !arvore.existe(id) {
            return Err("Este item não está mais aqui".into());
        }
        if protecao::nivel(&arvore.caminho(id)) == Protecao::Bloqueado {
            return Err("O Windows usa este item, e ele não pode ser liberado".into());
        }
        if digitado != arvore.no(id).nome.to_string_lossy() {
            return Err("O nome digitado não é igual ao do item".into());
        }
        self.liberados.insert(id);
        Ok(())
    }

    pub fn liberado(&self, id: Id) -> bool {
        self.liberados.contains(&id)
    }

    /// Verdadeiro se o item vai para a Lixeira, por ele mesmo ou por uma pasta acima.
    pub fn inclui(&self, arvore: &Arvore, id: Id) -> bool {
        self.marca(arvore, id) != Marca::Nenhuma
    }

    pub fn marca(&self, arvore: &Arvore, id: Id) -> Marca {
        let mut acima = arvore.com_ancestrais(id).skip(1);
        if acima.any(|id| self.marcados.contains(&id)) {
            Marca::Herdada
        } else if self.marcados.contains(&id) {
            Marca::Direta
        } else {
            Marca::Nenhuma
        }
    }

    /// Do maior para o menor.
    pub fn itens(&self, arvore: &Arvore) -> Vec<Id> {
        let mut ids: Vec<Id> = self
            .marcados
            .iter()
            .copied()
            .filter(|&id| arvore.existe(id))
            .collect();
        ids.sort_by_key(|&id| (std::cmp::Reverse(arvore.no(id).tamanho), id));
        ids
    }

    pub fn total(&self, arvore: &Arvore) -> Total {
        let mut total = Total {
            itens: 0,
            arquivos: 0,
            tamanho: 0,
        };
        for id in self.itens(arvore) {
            let no = arvore.no(id);
            total.itens += 1;
            total.tamanho += no.tamanho;
            total.arquivos += no.arquivos + u64::from(no.tipo == Tipo::Arquivo);
        }
        total
    }
}
