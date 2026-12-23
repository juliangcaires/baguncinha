//! Comandos que marcam, revisam, limpam e desfazem.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

use motor::duplicados::Grupo;
use motor::lixeira;
use motor::lixo::{self, TipoLixo};
use motor::protecao::Protecao;
use motor::selecao::{Selecao, Total};
use motor::{disco, limpeza, Arvore, Id, Tipo};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::analise::{self, Item};
use crate::estado::{agora, Estado, Resposta, Sessao, UltimaLimpeza};

/// A tela de revisão mostra os maiores; o total sempre conta todos.
const MAXIMO_NA_REVISAO: usize = 1000;

/// Muda a seleção e devolve o novo total, que aparece no rodapé.
fn alterar(
    estado: &Estado,
    mudar: impl FnOnce(&Sessao, &Arvore, &mut Selecao) -> Resposta<()>,
) -> Resposta<Total> {
    let sessao = estado.sessao()?;
    let mut selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    mudar(&sessao, &arvore, &mut selecao)?;
    Ok(selecao.total(&arvore))
}

#[tauri::command(async)]
pub fn marcar(estado: State<Estado>, ids: Vec<Id>, marcado: bool) -> Resposta<Total> {
    alterar(&estado, |_, arvore, selecao| {
        if marcado {
            selecao.marcar(arvore, ids);
        } else {
            selecao.desmarcar(ids);
        }
        Ok(())
    })
}

/// Marca as linhas entre duas posições da lista (Shift + clique).
#[tauri::command(async)]
pub fn marcar_intervalo(estado: State<Estado>, de: usize, ate: usize) -> Resposta<Total> {
    let sessao = estado.sessao()?;
    let ids: Vec<Id> = {
        let lista = sessao.lista.lock().unwrap();
        let fim = de.max(ate).min(lista.len().saturating_sub(1));
        let linhas = lista.get(de.min(ate)..=fim).unwrap_or_default();
        linhas.iter().map(|linha| linha.id).collect()
    };
    marcar(estado, ids, true)
}

/// Marca tudo da lista aberta (Ctrl + A). O que está em pasta expandida já entra com ela.
#[tauri::command(async)]
pub fn marcar_tudo(estado: State<Estado>) -> Resposta<Total> {
    let sessao = estado.sessao()?;
    let ids: Vec<Id> = {
        let lista = sessao.lista.lock().unwrap();
        let primeiro_nivel = lista.iter().filter(|linha| linha.nivel == 0);
        primeiro_nivel.map(|linha| linha.id).collect()
    };
    marcar(estado, ids, true)
}

#[tauri::command(async)]
pub fn desmarcar_tudo(estado: State<Estado>) -> Resposta<Total> {
    alterar(&estado, |_, _, selecao| {
        selecao.desmarcar_tudo();
        Ok(())
    })
}

/// Marca o lixo detectado: um tipo só ou, sem `tipo`, todos.
#[tauri::command(async)]
pub fn marcar_lixo(estado: State<Estado>, tipo: Option<TipoLixo>) -> Resposta<Total> {
    alterar(&estado, |_, arvore, selecao| {
        let lixos = lixo::detectar(arvore, agora());
        let escolhidos = lixos
            .iter()
            .filter(|lixo| tipo.is_none_or(|tipo| tipo == lixo.explicacao.tipo));
        selecao.marcar(arvore, escolhidos.map(|lixo| lixo.id));
        Ok(())
    })
}

/// Marca todas as cópias do grupo, menos a escolhida para ficar.
#[tauri::command(async)]
pub fn marcar_copias(estado: State<Estado>, grupo: usize, manter: Id) -> Resposta<Total> {
    alterar(&estado, |sessao, arvore, selecao| {
        let duplicados = sessao.duplicados.lock().unwrap();
        let grupo = duplicados
            .as_ref()
            .and_then(|grupos| grupos.get(grupo))
            .ok_or("Este grupo não existe mais")?;
        if !grupo.copias.iter().any(|copia| copia.id == manter) {
            return Err("A cópia que fica precisa ser do grupo".into());
        }
        marcar_menos(arvore, selecao, grupo, manter);
        Ok(())
    })
}

/// Faz o mesmo para todos os grupos, mantendo sempre a cópia mais antiga.
#[tauri::command(async)]
pub fn manter_mais_antigas(estado: State<Estado>) -> Resposta<Total> {
    alterar(&estado, |sessao, arvore, selecao| {
        let duplicados = sessao.duplicados.lock().unwrap();
        for grupo in duplicados.iter().flatten() {
            let mais_antiga = grupo.copias.iter().find(|copia| arvore.existe(copia.id));
            if let Some(fica) = mais_antiga {
                marcar_menos(arvore, selecao, grupo, fica.id);
            }
        }
        Ok(())
    })
}

fn marcar_menos(arvore: &Arvore, selecao: &mut Selecao, grupo: &Grupo, fica: Id) {
    selecao.desmarcar([fica]);
    let outras = grupo.copias.iter().map(|copia| copia.id);
    selecao.marcar(arvore, outras.filter(|&id| id != fica));
}

#[tauri::command(async)]
pub fn liberar_protegido(estado: State<Estado>, id: Id, digitado: String) -> Resposta<Total> {
    alterar(&estado, |_, arvore, selecao| {
        selecao.liberar(arvore, id, &digitado)?;
        selecao.marcar(arvore, [id]);
        Ok(())
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Revisao {
    itens: Vec<ItemRevisado>,
    total: Total,
    disco: Option<DiscoNaRevisao>,
    /// Motivos que impedem a limpeza inteira. Vazio = pode limpar.
    impedimentos: Vec<String>,
    /// Coisas que a pessoa precisa saber, mas que não impedem.
    avisos: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemRevisado {
    #[serde(flatten)]
    item: Item,
    pasta: String,
    motivo: &'static str,
    /// Sozinho já é maior que a Lixeira.
    nao_cabe: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoNaRevisao {
    raiz: String,
    total: u64,
    livre: u64,
    lixeira_usada: u64,
    lixeira_limite: u64,
}

#[tauri::command(async)]
pub fn revisar(estado: State<Estado>) -> Resposta<Revisao> {
    let sessao = estado.sessao()?;
    if !sessao.scan.terminou() {
        return Err("Espere o scan terminar para revisar a limpeza".into());
    }
    let selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    let duplicados = sessao.duplicados.lock().unwrap();
    let ids = selecao.itens(&arvore);
    let total = selecao.total(&arvore);

    let mut impedimentos = Vec::new();
    let (disco, limite) = match ler_disco(&arvore.caminho(Arvore::RAIZ)) {
        Ok(disco) => {
            let limite = disco.lixeira_limite;
            if total.tamanho > limite {
                impedimentos.push(
                    "A seleção é maior que a Lixeira deste disco. Tire itens ou aumente o limite nas propriedades da Lixeira.".into(),
                );
            } else if total.tamanho + disco.lixeira_usada > limite {
                impedimentos.push(
                    "Não sobra espaço na Lixeira, e o Windows apagaria de vez o que já está nela. Esvazie a Lixeira ou tire itens.".into(),
                );
            }
            (Some(disco), limite)
        }
        Err(motivo) => {
            impedimentos.push(motivo);
            (None, u64::MAX)
        }
    };

    let copias: std::collections::HashSet<Id> = duplicados
        .iter()
        .flatten()
        .flat_map(|grupo| grupo.copias.iter().map(|copia| copia.id))
        .collect();
    let sem_copia = duplicados
        .iter()
        .flatten()
        .filter(|grupo| {
            let mut vivas = grupo
                .copias
                .iter()
                .filter(|c| arvore.existe(c.id))
                .peekable();
            vivas.peek().is_some() && vivas.all(|copia| selecao.inclui(&arvore, copia.id))
        })
        .count();
    let mut avisos = Vec::new();
    if sem_copia > 0 {
        avisos.push(format!(
            "Todas as cópias de {sem_copia} {} duplicados estão na limpeza. Nenhuma vai ficar.",
            if sem_copia == 1 {
                "grupo de"
            } else {
                "grupos de"
            }
        ));
    }

    let agora = agora();
    let itens = ids
        .iter()
        .take(MAXIMO_NA_REVISAO)
        .map(|&id| {
            let item = analise::item(&arvore, &selecao, id, agora);
            let motivo = match &item.lixo {
                _ if item.protecao == Protecao::Protegido => "Protegido, liberado por você",
                Some(explicacao) => explicacao.rotulo,
                None if copias.contains(&id) => "Duplicado",
                None => "Marcado por você",
            };
            ItemRevisado {
                pasta: analise::pasta_de(&arvore, id),
                motivo,
                nao_cabe: item.tamanho > limite,
                item,
            }
        })
        .collect();
    Ok(Revisao {
        itens,
        total,
        disco,
        impedimentos,
        avisos,
    })
}

fn ler_disco(caminho: &Path) -> Resposta<DiscoNaRevisao> {
    let raiz = disco::raiz_do_disco(caminho)
        .ok_or("Pastas de rede não têm Lixeira, e o app não apaga nada de vez.")?;
    let lixeira = lixeira::consultar(&raiz)?;
    let (total, livre) = disco::espaco(&raiz).ok_or("Não deu para ler o espaço do disco.")?;
    Ok(DiscoNaRevisao {
        raiz,
        total,
        livre,
        lixeira_usada: lixeira.usado,
        lixeira_limite: lixeira.limite,
    })
}

#[derive(Serialize, Default)]
pub struct Versionados {
    itens: Vec<Id>,
    /// Algum repositório não pôde ser lido; a tela avisa em vez de calar.
    falhou: bool,
}

/// Itens marcados que têm arquivos no Git: apagá-los vira mudança no projeto.
/// Fica fora de `revisar` porque chama o Git e pode demorar.
#[tauri::command(async)]
pub fn versionados(estado: State<Estado>) -> Resposta<Versionados> {
    let sessao = estado.sessao()?;
    let itens: Vec<(Id, PathBuf)> = {
        let selecao = sessao.selecao.lock().unwrap();
        let arvore = sessao.scan.arvore();
        let ids = selecao.itens(&arvore);
        ids.into_iter().map(|id| (id, arvore.caminho(id))).collect()
    };
    // Uma chamada por repositório, com todos os itens dele: abrir um processo do Git
    // por item levaria muitos segundos.
    let mut repositorios: HashMap<PathBuf, Vec<(Id, String)>> = HashMap::new();
    for (id, caminho) in itens {
        let raiz = caminho
            .ancestors()
            .skip(1)
            .find(|pasta| pasta.join(".git").exists());
        if let Some(raiz) = raiz {
            // O Git escreve os caminhos a partir da raiz e com barra normal.
            let relativo = caminho.strip_prefix(raiz).unwrap_or(&caminho);
            let relativo = relativo.to_string_lossy().replace('\\', "/");
            let raiz = raiz.to_path_buf();
            repositorios.entry(raiz).or_default().push((id, relativo));
        }
    }
    let mut achados = Versionados::default();
    for (raiz, itens) in &repositorios {
        // Em lotes, porque o Windows limita o tamanho da linha de comando.
        for lote in itens.chunks(50) {
            let Some(arquivos) = arquivos_no_git(raiz, lote) else {
                achados.falhou = true;
                continue;
            };
            let no_git = lote.iter().filter(|(_, item)| {
                let item = item.to_lowercase();
                arquivos.iter().any(|arquivo| {
                    let resto = arquivo.strip_prefix(&item);
                    resto.is_some_and(|resto| resto.is_empty() || resto.starts_with('/'))
                })
            });
            achados.itens.extend(no_git.map(|(id, _)| *id));
        }
    }
    Ok(achados)
}

/// Arquivos que o Git guarda dentro dos itens, em minúsculas. `None` se o Git falhar ou faltar.
fn arquivos_no_git(raiz: &Path, itens: &[(Id, String)]) -> Option<Vec<String>> {
    use std::os::windows::process::CommandExt;
    const SEM_JANELA: u32 = 0x0800_0000;
    let saida = std::process::Command::new("git")
        // O `fsmonitor` de um repositório qualquer poderia rodar um programa.
        .args(["-c", "core.fsmonitor=false"])
        // Lê também repositórios criados por outro usuário do Windows.
        .args(["-c", "safe.directory=*", "-C"])
        .arg(raiz)
        .args(["--literal-pathspecs", "ls-files", "-z", "--"])
        .args(itens.iter().map(|(_, item)| item))
        .creation_flags(SEM_JANELA)
        .output()
        .ok()
        .filter(|saida| saida.status.success())?;
    let texto = String::from_utf8_lossy(&saida.stdout).to_lowercase();
    let arquivos = texto.split('\0').filter(|arquivo| !arquivo.is_empty());
    Some(arquivos.map(String::from).collect())
}

#[derive(Clone, Serialize)]
struct EventoLimpeza {
    feitos: usize,
    total: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resultado {
    itens: usize,
    tamanho: u64,
    segundos: u64,
    falhas: Vec<Falha>,
    disco: Option<DiscoNaRevisao>,
}

#[derive(Serialize)]
pub struct Falha {
    caminho: String,
    motivo: String,
}

/// Solta a trava mesmo se algo falhar no meio, como um `using` do C#.
struct Ocupado<'a>(&'a AtomicBool);

impl<'a> Ocupado<'a> {
    fn iniciar(trava: &'a AtomicBool) -> Resposta<Self> {
        if trava.swap(true, Relaxed) {
            return Err("Já existe uma limpeza em andamento".into());
        }
        Ok(Self(trava))
    }
}

impl Drop for Ocupado<'_> {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

/// `revisado` é o total que a pessoa viu na revisão. Se a seleção mudou, nada acontece.
#[tauri::command(async)]
pub fn limpar(
    app: AppHandle,
    estado: State<Estado>,
    itens: usize,
    tamanho: u64,
) -> Resposta<Resultado> {
    let _ocupado = Ocupado::iniciar(&estado.ocupado)?;
    let revisao = revisar(estado.clone())?;
    if let Some(impedimento) = revisao.impedimentos.first() {
        return Err(impedimento.clone());
    }
    if revisao.total.itens != itens || revisao.total.tamanho != tamanho || itens == 0 {
        return Err("A seleção mudou depois da revisão. Confira de novo.".into());
    }

    let sessao = estado.sessao()?;
    let inicio = Instant::now();
    let ids = sessao.selecao.lock().unwrap().itens(&sessao.scan.arvore());
    let mut movidos = Vec::new();
    let mut falhas = Vec::new();
    let mut liberado = 0;
    for (feitos, &id) in ids.iter().enumerate() {
        let evento = EventoLimpeza {
            feitos,
            total: ids.len(),
        };
        let _ = app.emit("limpeza", evento);
        // As travas são soltas antes de mover, que pode demorar.
        let (validado, caminho, tamanho) = {
            let selecao = sessao.selecao.lock().unwrap();
            let arvore = sessao.scan.arvore();
            (
                limpeza::validar(&arvore, &selecao, id),
                analise::caminho(&arvore, id),
                arvore.no(id).tamanho,
            )
        };
        match validado.and_then(|caminho| lixeira::mover(&caminho)) {
            Ok(movido) => {
                movidos.push((id, movido));
                liberado += tamanho;
            }
            Err(motivo) => falhas.push(Falha { caminho, motivo }),
        }
    }

    let feitos: Vec<Id> = movidos.iter().map(|(id, _)| *id).collect();
    sessao.selecao.lock().unwrap().desmarcar(feitos.clone());
    sessao.scan.alterar_arvore(|arvore| {
        for &id in &feitos {
            arvore.remover(id);
        }
    });
    if !movidos.is_empty() {
        *estado.ultima_limpeza.lock().unwrap() = Some(UltimaLimpeza {
            sessao: sessao.numero,
            itens: movidos,
        });
    }
    let raiz = sessao.scan.arvore().caminho(Arvore::RAIZ);
    Ok(Resultado {
        itens: feitos.len(),
        tamanho: liberado,
        segundos: inicio.elapsed().as_secs(),
        falhas,
        disco: ler_disco(&raiz).ok(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Desfeito {
    itens: usize,
    falhas: Vec<Falha>,
    /// Um scan novo foi feito depois da limpeza, e ele não sabe dos itens que voltaram.
    escanear_de_novo: bool,
}

#[tauri::command(async)]
pub fn desfazer(estado: State<Estado>) -> Resposta<Desfeito> {
    let _ocupado = Ocupado::iniciar(&estado.ocupado)?;
    let ultima = estado.ultima_limpeza.lock().unwrap().take();
    let ultima = ultima.ok_or("Não há limpeza para desfazer")?;
    let mut voltaram = Vec::new();
    let mut continuam = Vec::new();
    let mut falhas = Vec::new();
    for (id, movido) in ultima.itens {
        match lixeira::restaurar(&movido) {
            Ok(()) => voltaram.push(id),
            Err(motivo) => {
                falhas.push(Falha {
                    caminho: movido.origem.to_string_lossy().into_owned(),
                    motivo,
                });
                continuam.push((id, movido));
            }
        }
    }
    // O que falhou continua guardado, para a pessoa resolver e tentar de novo.
    if !continuam.is_empty() {
        *estado.ultima_limpeza.lock().unwrap() = Some(UltimaLimpeza {
            sessao: ultima.sessao,
            itens: continuam,
        });
    }
    let sessao = estado.sessao()?;
    let mesma_sessao = sessao.numero == ultima.sessao;
    if mesma_sessao {
        sessao.scan.alterar_arvore(|arvore| {
            for &id in &voltaram {
                arvore.restaurar(id);
            }
        });
    }
    Ok(Desfeito {
        itens: voltaram.len(),
        falhas,
        escanear_de_novo: !mesma_sessao,
    })
}

/// Usado por `sistema` para só abrir itens que estão na árvore.
pub fn caminho_do_item(estado: &Estado, id: Id) -> Resposta<(std::path::PathBuf, Tipo)> {
    let sessao = estado.sessao()?;
    let arvore = sessao.scan.arvore();
    analise::existe(&arvore, id)?;
    Ok((arvore.caminho(id), arvore.no(id).tipo))
}
