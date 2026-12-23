//! Última conferência antes da Lixeira. Entre o scan e o clique, o disco pode ter mudado,
//! então cada item é validado de novo no disco, e não só na memória.

use std::fs;
use std::path::{Path, PathBuf};

use crate::arvore::{para_leitura, Arvore, Id, No, Tipo};
use crate::scan::segundos;
use crate::selecao::{Marca, Selecao};

/// Devolve o caminho pronto para mover, ou o motivo da recusa em texto para a tela.
pub fn validar(arvore: &Arvore, selecao: &Selecao, id: Id) -> Result<PathBuf, String> {
    // Confere a proteção de novo, sem confiar que `marcar` já fez isso.
    if !selecao.pode_marcar(arvore, id) || selecao.marca(arvore, id) != Marca::Direta {
        return Err("não está liberado para limpeza".into());
    }
    let caminho = arvore.caminho(id);
    if nome_ambiguo(&caminho) {
        return Err("tem nome terminado em ponto ou espaço, que a Lixeira não aceita".into());
    }
    conferir_pasta(&caminho)?;
    conferir_item(&caminho, arvore.no(id))?;
    Ok(caminho)
}

/// A Lixeira entenderia `C:\pasta.` como `C:\pasta`, que é outro item.
fn nome_ambiguo(caminho: &Path) -> bool {
    caminho.components().any(|parte| {
        let parte = parte.as_os_str().to_string_lossy();
        parte.ends_with(' ') || parte.ends_with('.')
    })
}

/// Se alguém trocou uma pasta do caminho por um atalho depois do scan, o mesmo caminho
/// leva a outro lugar. Compara com o endereço real para não seguir o atalho.
fn conferir_pasta(caminho: &Path) -> Result<(), String> {
    let pasta = para_leitura(caminho.parent().ok_or("não tem pasta")?);
    let real = fs::canonicalize(&pasta).map_err(|_| "a pasta dele não está mais lá")?;
    let texto = |p: &Path| {
        let texto = p.to_string_lossy().to_lowercase();
        // `canonicalize` escreve caminhos de rede como `\\?\UNC\servidor`.
        texto.replacen(r"\\?\unc\", r"\\", 1)
    };
    if texto(&real) != texto(&pasta) {
        return Err("a pasta dele mudou de lugar desde o scan".into());
    }
    Ok(())
}

fn conferir_item(caminho: &Path, no: &No) -> Result<(), String> {
    let dados = fs::symlink_metadata(para_leitura(caminho)).map_err(|_| "não está mais lá")?;
    let mesmo_tipo = !dados.is_symlink() && dados.is_dir() == (no.tipo == Tipo::Pasta);
    let mesmo_conteudo = no.tipo == Tipo::Pasta
        || dados.len() == no.tamanho
            && dados.modified().map(segundos).unwrap_or(0) == no.ultima_modificacao();
    if mesmo_tipo && mesmo_conteudo {
        Ok(())
    } else {
        Err("mudou desde o scan; escaneie de novo".into())
    }
}
