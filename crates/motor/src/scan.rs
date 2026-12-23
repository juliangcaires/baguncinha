//! Scan paralelo. Cada pasta vira uma tarefa do `rayon` (parecido com `Parallel.ForEach`).
//! A leitura do disco acontece sem trava; só a inserção na árvore trava, e por pouco tempo.
//! Assim a interface consegue ler a árvore enquanto o scan continua.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, RwLock, RwLockReadGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::arvore::{Arvore, Entrada, Id, Tipo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Situacao {
    Escaneando,
    Pausado,
    Concluido,
    Cancelado,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progresso {
    pub situacao: Situacao,
    pub arquivos: u64,
    pub pastas: u64,
    pub tamanho: u64,
    /// Uma das pastas sendo lidas agora.
    pub pasta_atual: String,
}

pub struct Scan {
    /// Caminho no formato `\\?\C:\...`, usado só para ler o disco. Ele aceita caminhos
    /// longos e nomes terminados em ponto, que o formato comum do Windows confundiria.
    raiz_leitura: PathBuf,
    arvore: RwLock<Arvore>,
    pasta_atual: Mutex<Id>,
    iniciado: AtomicBool,
    pausado: AtomicBool,
    cancelado: AtomicBool,
    terminou: AtomicBool,
}

impl Scan {
    /// Confere se a pasta existe. O disco só é percorrido em `executar`.
    pub fn novo(raiz: &Path) -> io::Result<Self> {
        let raiz_leitura = fs::canonicalize(completar_disco(raiz))?;
        let raiz = sem_prefixo(&raiz_leitura);
        if !raiz_leitura.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "o caminho não é uma pasta",
            ));
        }
        Ok(Self {
            raiz_leitura,
            arvore: RwLock::new(Arvore::nova(&raiz)),
            pasta_atual: Mutex::new(Arvore::RAIZ),
            iniciado: AtomicBool::new(false),
            pausado: AtomicBool::new(false),
            cancelado: AtomicBool::new(false),
            terminou: AtomicBool::new(false),
        })
    }

    /// Percorre tudo e só então retorna: chame de uma thread própria.
    /// `ao_progresso` roda a cada `intervalo`, em outra thread.
    pub fn executar(&self, intervalo: Duration, ao_progresso: impl Fn(Progresso) + Send) {
        let repetido = self.iniciado.swap(true, Relaxed);
        assert!(!repetido, "cada Scan roda uma vez só; crie outro");

        // O canal só avisa que o scan acabou, para a thread de progresso parar na hora.
        let (fim, espera_fim) = mpsc::channel::<()>();
        thread::scope(|threads| {
            threads.spawn(move || {
                while espera_fim.recv_timeout(intervalo) == Err(RecvTimeoutError::Timeout) {
                    ao_progresso(self.progresso());
                }
            });
            rayon::scope(|tarefas| {
                self.ler_pasta(tarefas, self.raiz_leitura.clone(), Arvore::RAIZ);
            });
            drop(fim);
        });
        self.terminou.store(true, Relaxed);
    }

    pub fn pausar(&self, pausado: bool) {
        self.pausado.store(pausado, Relaxed);
    }

    /// O que já foi lido continua na árvore.
    pub fn cancelar(&self) {
        self.cancelado.store(true, Relaxed);
    }

    /// Acesso de leitura à árvore. Segure por pouco tempo: o scan espera enquanto isso.
    pub fn arvore(&self) -> RwLockReadGuard<'_, Arvore> {
        self.arvore.read().unwrap()
    }

    /// Verdadeiro quando nenhuma tarefa mexe mais na árvore (terminou ou foi cancelado).
    pub fn terminou(&self) -> bool {
        self.terminou.load(Relaxed)
    }

    /// Tira ou devolve itens da árvore depois de uma limpeza ou de um desfazer.
    pub fn alterar_arvore(&self, alterar: impl FnOnce(&mut Arvore)) {
        alterar(&mut self.arvore.write().unwrap());
    }

    pub fn progresso(&self) -> Progresso {
        let pasta_atual = *self.pasta_atual.lock().unwrap();
        let arvore = self.arvore();
        let raiz = arvore.raiz();
        Progresso {
            situacao: self.situacao(),
            arquivos: raiz.arquivos,
            pastas: raiz.pastas,
            tamanho: raiz.tamanho,
            pasta_atual: arvore.caminho(pasta_atual).display().to_string(),
        }
    }

    fn situacao(&self) -> Situacao {
        if self.cancelado.load(Relaxed) {
            Situacao::Cancelado
        } else if self.terminou.load(Relaxed) {
            Situacao::Concluido
        } else if self.pausado.load(Relaxed) {
            Situacao::Pausado
        } else {
            Situacao::Escaneando
        }
    }

    /// `'e` diz ao compilador que o `Scan` vive mais que todas as tarefas criadas aqui.
    fn ler_pasta<'e>(&'e self, tarefas: &rayon::Scope<'e>, pasta: PathBuf, id: Id) {
        while self.pausado.load(Relaxed) && !self.cancelado.load(Relaxed) {
            thread::sleep(Duration::from_millis(50));
        }
        if self.cancelado.load(Relaxed) {
            return;
        }
        *self.pasta_atual.lock().unwrap() = id;

        let (entradas, completa) = listar(&pasta);
        // Guarda a posição e o nome das subpastas antes de entregar a lista à árvore.
        let subpastas: Vec<(usize, PathBuf)> = entradas
            .iter()
            .enumerate()
            .filter(|(_, e)| e.tipo == Tipo::Pasta)
            .map(|(posicao, e)| (posicao, pasta.join(&e.nome)))
            .collect();

        let primeiro = {
            let mut arvore = self.arvore.write().unwrap();
            if !completa {
                arvore.marcar_sem_acesso(id);
            }
            arvore.inserir_filhos(id, entradas)
        }; // a trava é solta aqui

        for (posicao, caminho) in subpastas {
            let filho = primeiro + posicao as Id;
            tarefas.spawn(move |tarefas| self.ler_pasta(tarefas, caminho, filho));
        }
    }
}

/// Lê uma pasta sem entrar nas subpastas. O `bool` é falso se algo não pôde ser lido.
fn listar(pasta: &Path) -> (Vec<Entrada>, bool) {
    let Ok(itens) = fs::read_dir(pasta) else {
        return (Vec::new(), false);
    };
    let mut entradas = Vec::new();
    let mut completa = true;
    for item in itens {
        // No Windows, `metadata` já vem junto com a listagem: não abre cada arquivo.
        match item.and_then(|item| Ok((item.file_name(), item.metadata()?))) {
            Ok((nome, dados)) => entradas.push(criar_entrada(nome, &dados)),
            Err(_) => completa = false,
        }
    }
    (entradas, completa)
}

fn criar_entrada(nome: std::ffi::OsString, dados: &fs::Metadata) -> Entrada {
    // Junctions também respondem `is_symlink`. Não entrar nelas evita voltas sem fim
    // e impede contar o mesmo conteúdo duas vezes.
    let tipo = if dados.is_symlink() {
        Tipo::Link
    } else if dados.is_dir() {
        Tipo::Pasta
    } else {
        Tipo::Arquivo
    };
    Entrada {
        nome,
        tipo,
        tamanho: if tipo == Tipo::Arquivo {
            dados.len()
        } else {
            0
        },
        modificado: dados.modified().map(segundos).unwrap_or(0),
    }
}

/// Segundos desde 1970; negativo para datas anteriores.
pub fn segundos(data: SystemTime) -> i64 {
    match data.duration_since(UNIX_EPOCH) {
        Ok(depois) => depois.as_secs() as i64,
        Err(antes) => -(antes.duration().as_secs() as i64),
    }
}

/// No Windows, "C:" sozinho quer dizer "pasta atual do disco C", e não a raiz dele.
fn completar_disco(raiz: &Path) -> PathBuf {
    let texto = raiz.to_string_lossy();
    if cfg!(windows) && texto.len() == 2 && texto.ends_with(':') {
        return PathBuf::from(format!("{texto}\\"));
    }
    raiz.to_path_buf()
}

/// Tira o `\\?\` que `canonicalize` põe na frente, para mostrar o caminho como no Explorer.
/// O resultado é sempre o caminho real: se a pessoa escolher um atalho para `C:\Windows`,
/// a proteção vê `C:\Windows`.
fn sem_prefixo(caminho: &Path) -> PathBuf {
    let texto = caminho.to_string_lossy();
    if let Some(rede) = texto.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rede}"));
    }
    match texto.strip_prefix(r"\\?\") {
        Some(resto) => PathBuf::from(resto),
        None => caminho.to_path_buf(),
    }
}
