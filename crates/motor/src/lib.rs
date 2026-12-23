//! Motor do Baguncinha. Não conhece Tauri nem interface: recebe um caminho e devolve dados.
//!
//! - `scan`: percorre o disco em paralelo e preenche a `arvore`
//! - `lista` e `busca`: linhas do Explorador, com ordenação e filtros
//! - `agregacao`: maiores arquivos, tipos, idade e blocos do mapa
//! - `lixo`: o que ferramentas recriam sozinhas, instaladores velhos e temporários
//! - `duplicados`: arquivos com o mesmo conteúdo
//! - `protecao`: o que nunca é oferecido para limpeza
//! - `programas`: jogos e programas instalados
//! - `relatorio`: para onde vai o espaço e o que vale a pena olhar
//! - `selecao`: o que a pessoa marcou
//! - `limpeza`: revisão e validação antes de mover qualquer coisa
//! - `lixeira` e `disco`: conversa com o Windows

pub mod agregacao;
pub mod arvore;
pub mod busca;
#[cfg(windows)]
pub mod disco;
pub mod duplicados;
pub mod limpeza;
pub mod lista;
#[cfg(windows)]
pub mod lixeira;
pub mod lixo;
#[cfg(windows)]
pub mod programas;
pub mod protecao;
#[cfg(windows)]
pub mod relatorio;
pub mod scan;
pub mod selecao;

pub use arvore::{Arvore, Id, No, Tipo};
pub use scan::{Progresso, Scan, Situacao};
