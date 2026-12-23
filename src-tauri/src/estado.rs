//! O que fica na memória entre um comando e outro, como um serviço singleton no .NET.
//!
//! Regra para o app não congelar: quem usa mais de uma trava pega sempre nesta ordem:
//! seleção, árvore, duplicados.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, RwLock};
use std::time::SystemTime;

use motor::duplicados::Grupo;
use motor::lista::Linha;
use motor::lixeira::Movido;
use motor::selecao::Selecao;
use motor::{Id, Scan};

/// Erros viram texto pronto para a tela.
pub type Resposta<T> = Result<T, String>;

/// Um scan e tudo que depende dele. Escanear de novo cria outra sessão.
pub struct Sessao {
    /// Vai em cada evento, para a interface ignorar avisos de um scan antigo.
    pub numero: u32,
    pub scan: Scan,
    pub selecao: Mutex<Selecao>,
    pub lista: Mutex<Vec<Linha>>,
    /// `None` enquanto a pessoa não pediu a busca de duplicados.
    pub duplicados: Mutex<Option<Vec<Grupo>>>,
    pub procurando: AtomicBool,
    pub cancelar_duplicados: AtomicBool,
}

/// O necessário para desfazer a última limpeza.
pub struct UltimaLimpeza {
    pub sessao: u32,
    pub itens: Vec<(Id, Movido)>,
}

#[derive(Default)]
pub struct Estado {
    sessao: RwLock<Option<Arc<Sessao>>>,
    ultimo_numero: AtomicU32,
    pub ultima_limpeza: Mutex<Option<UltimaLimpeza>>,
    /// Limpar e desfazer nunca rodam juntos.
    pub ocupado: AtomicBool,
}

impl Estado {
    pub fn sessao(&self) -> Resposta<Arc<Sessao>> {
        let sessao = self.sessao.read().unwrap().clone();
        sessao.ok_or_else(|| "Escolha um disco ou uma pasta para escanear".into())
    }

    /// Troca o scan atual, cancelando o anterior.
    pub fn trocar_scan(&self, scan: Scan) -> Arc<Sessao> {
        let sessao = Arc::new(Sessao {
            numero: self.ultimo_numero.fetch_add(1, Relaxed) + 1,
            scan,
            selecao: Mutex::default(),
            lista: Mutex::default(),
            duplicados: Mutex::default(),
            procurando: AtomicBool::new(false),
            cancelar_duplicados: AtomicBool::new(false),
        });
        let anterior = self.sessao.write().unwrap().replace(sessao.clone());
        if let Some(anterior) = anterior {
            anterior.scan.cancelar();
            anterior.cancelar_duplicados.store(true, Relaxed);
        }
        sessao
    }
}

pub fn agora() -> i64 {
    motor::scan::segundos(SystemTime::now())
}
