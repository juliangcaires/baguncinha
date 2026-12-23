//! A árvore é uma lista única (`Vec`) de nós, e cada nó aponta para os outros pelo
//! índice, como uma tabela com chave estrangeira. Em Rust isso evita as referências
//! cruzadas entre pai e filho, que são trabalhosas, e ocupa menos memória.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Posição do nó na lista. A raiz é sempre 0.
pub type Id = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tipo {
    Pasta,
    Arquivo,
    /// Junction ou link simbólico: aparece na lista, mas não é percorrido e vale 0 bytes.
    Link,
}

#[derive(Debug)]
pub struct No {
    /// `OsString` guarda o nome exato do Windows, mesmo que não seja Unicode válido.
    /// Na raiz, é o caminho completo.
    pub nome: OsString,
    pub pai: Option<Id>,
    pub filhos: Vec<Id>,
    pub tipo: Tipo,
    /// Em pastas, a soma de tudo que há dentro.
    pub tamanho: u64,
    pub arquivos: u64,
    pub pastas: u64,
    /// Segundos desde 1970. Em pastas, a data da própria pasta.
    modificado: i64,
    /// Em pastas, a data do arquivo mais recente que há dentro.
    arquivo_mais_recente: Option<i64>,
    /// O Windows não deixou ler esta pasta, então o total pode estar menor que o real.
    pub sem_acesso: bool,
    /// Foi para a Lixeira pelo app. O nó continua na lista para o desfazer.
    removido: bool,
}

impl No {
    /// Pastas usam o arquivo mais recente de dentro, que diz melhor se ainda estão em uso.
    pub fn ultima_modificacao(&self) -> i64 {
        self.arquivo_mais_recente.unwrap_or(self.modificado)
    }
}

/// O que o scan leu do disco sobre um item, antes de ele entrar na árvore.
#[derive(Debug)]
pub struct Entrada {
    pub nome: OsString,
    pub tipo: Tipo,
    pub tamanho: u64,
    pub modificado: i64,
}

#[derive(Debug)]
pub struct Arvore {
    nos: Vec<No>,
}

impl Arvore {
    pub const RAIZ: Id = 0;

    pub fn nova(raiz: &Path) -> Self {
        let entrada = Entrada {
            nome: raiz.as_os_str().to_owned(),
            tipo: Tipo::Pasta,
            tamanho: 0,
            modificado: 0,
        };
        Self {
            nos: vec![criar_no(entrada, None)],
        }
    }

    pub fn no(&self, id: Id) -> &No {
        &self.nos[id as usize]
    }

    pub fn raiz(&self) -> &No {
        self.no(Self::RAIZ)
    }

    /// Todos os itens que ainda existem, começando pela raiz.
    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.ids_dentro(Self::RAIZ)
    }

    /// A própria pasta e tudo que há dentro dela, em qualquer nível.
    pub fn ids_dentro(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let mut pendentes = vec![id];
        std::iter::from_fn(move || {
            let id = pendentes.pop()?;
            pendentes.extend(&self.no(id).filhos);
            Some(id)
        })
    }

    /// Falso para ids que não são desta árvore, para itens removidos e para o que estava neles.
    pub fn existe(&self, id: Id) -> bool {
        (id as usize) < self.nos.len() && !self.com_ancestrais(id).any(|id| self.no(id).removido)
    }

    /// O próprio item, depois o pai, o avô... até a raiz.
    pub fn com_ancestrais(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors(Some(id), |&id| self.no(id).pai)
    }

    pub fn arquivos(&self) -> impl Iterator<Item = (Id, &No)> {
        self.ids()
            .map(|id| (id, self.no(id)))
            .filter(|(_, no)| no.tipo == Tipo::Arquivo)
    }

    /// Monta o caminho completo subindo pelos pais.
    pub fn caminho(&self, id: Id) -> PathBuf {
        let nomes: Vec<&OsStr> = self
            .com_ancestrais(id)
            .map(|id| self.no(id).nome.as_os_str())
            .collect();
        nomes.iter().rev().collect()
    }

    pub fn filhos_por_tamanho(&self, id: Id) -> Vec<Id> {
        let mut filhos = self.no(id).filhos.clone();
        filhos.sort_by_key(|&f| std::cmp::Reverse(self.no(f).tamanho));
        filhos
    }

    pub fn marcar_sem_acesso(&mut self, id: Id) {
        self.nos[id as usize].sem_acesso = true;
    }

    /// Insere o conteúdo de uma pasta e já soma nos totais dela e de todas as pastas
    /// acima. Por isso os totais estão sempre certos, mesmo no meio do scan.
    /// Devolve o id do primeiro filho; os demais vêm em sequência, na mesma ordem.
    pub fn inserir_filhos(&mut self, pai: Id, entradas: Vec<Entrada>) -> Id {
        let primeiro = self.nos.len() as Id;
        let mut tamanho = 0;
        let mut arquivos = 0;
        let mut pastas = 0;
        let mut mais_recente = None;

        for entrada in entradas {
            match entrada.tipo {
                Tipo::Arquivo => {
                    arquivos += 1;
                    tamanho += entrada.tamanho;
                    mais_recente = mais_recente.max(Some(entrada.modificado));
                }
                Tipo::Pasta => pastas += 1,
                Tipo::Link => {}
            }
            self.nos.push(criar_no(entrada, Some(pai)));
        }
        self.nos[pai as usize].filhos = (primeiro..self.nos.len() as Id).collect();

        let mut atual = Some(pai);
        while let Some(id) = atual {
            let no = &mut self.nos[id as usize];
            no.tamanho += tamanho;
            no.arquivos += arquivos;
            no.pastas += pastas;
            // `None` é menor que qualquer `Some`, então `max` funciona direto no Option.
            no.arquivo_mais_recente = no.arquivo_mais_recente.max(mais_recente);
            atual = no.pai;
        }
        primeiro
    }

    /// Tira um item que foi para a Lixeira e desconta dos totais das pastas acima.
    pub fn remover(&mut self, id: Id) {
        let Some(pai) = self.no(id).pai else { return };
        if self.no(id).removido {
            return;
        }
        self.nos[id as usize].removido = true;
        self.nos[pai as usize].filhos.retain(|&filho| filho != id);
        self.recalcular_acima(id);
    }

    /// O contrário de `remover`, para o desfazer.
    pub fn restaurar(&mut self, id: Id) {
        let Some(pai) = self.no(id).pai else { return };
        if !self.no(id).removido {
            return;
        }
        self.nos[id as usize].removido = false;
        self.nos[pai as usize].filhos.push(id);
        self.recalcular_acima(id);
    }

    fn recalcular_acima(&mut self, id: Id) {
        let acima: Vec<Id> = self.com_ancestrais(id).skip(1).collect();
        for pasta in acima {
            let mut tamanho = 0;
            let mut arquivos = 0;
            let mut pastas = 0;
            let mut mais_recente = None;
            for &filho in &self.no(pasta).filhos {
                let no = self.no(filho);
                tamanho += no.tamanho;
                arquivos += no.arquivos + u64::from(no.tipo == Tipo::Arquivo);
                pastas += no.pastas + u64::from(no.tipo == Tipo::Pasta);
                mais_recente = mais_recente.max(match no.tipo {
                    Tipo::Arquivo => Some(no.modificado),
                    _ => no.arquivo_mais_recente,
                });
            }
            let no = &mut self.nos[pasta as usize];
            no.tamanho = tamanho;
            no.arquivos = arquivos;
            no.pastas = pastas;
            no.arquivo_mais_recente = mais_recente;
        }
    }
}

/// Caminho no formato `\\?\C:\...`, para ler o disco. Ele aceita caminhos longos e nomes
/// terminados em ponto, que o formato comum do Windows confundiria com outro arquivo.
pub fn para_leitura(caminho: &Path) -> PathBuf {
    let texto = caminho.as_os_str();
    if !cfg!(windows) || caminho.to_string_lossy().starts_with(r"\\") {
        return caminho.to_path_buf();
    }
    let mut leitura = OsString::from(r"\\?\");
    leitura.push(texto);
    leitura.into()
}

fn criar_no(entrada: Entrada, pai: Option<Id>) -> No {
    No {
        nome: entrada.nome,
        pai,
        filhos: Vec::new(),
        tipo: entrada.tipo,
        tamanho: entrada.tamanho,
        arquivos: 0,
        pastas: 0,
        modificado: entrada.modificado,
        arquivo_mais_recente: None,
        sem_acesso: false,
        removido: false,
    }
}
