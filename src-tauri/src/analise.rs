//! Comandos que só leem: scan, lista, detalhes, resumo e duplicados.
//!
//! `(async)` faz o comando rodar fora da thread da janela, para a interface não travar.

use std::sync::atomic::Ordering::Relaxed;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use motor::agregacao::{self, Fatia};
use motor::duplicados;
use motor::lista::{self, Consulta};
use motor::lixo::{self, Explicacao, TipoLixo};
use motor::protecao::{self, Protecao};
use motor::selecao::{Marca, Selecao};
use motor::{Arvore, Id, Progresso, Scan, Tipo};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::estado::{agora, Estado, Resposta};

const INTERVALO: Duration = Duration::from_millis(500);
/// Abaixo disso a busca demoraria muito para render quase nada.
const MENOR_DUPLICADO: u64 = 1024 * 1024;
const MAXIMO_DE_GRUPOS: usize = 2000;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EventoScan {
    sessao: u32,
    #[serde(flatten)]
    progresso: Progresso,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanIniciado {
    sessao: u32,
    raiz: String,
}

#[tauri::command(async)]
pub fn iniciar_scan(
    app: AppHandle,
    estado: State<Estado>,
    caminho: String,
) -> Resposta<ScanIniciado> {
    if estado.ocupado.load(Relaxed) {
        return Err("Espere a limpeza terminar para escanear de novo".into());
    }
    let scan = Scan::novo(caminho.as_ref())
        .map_err(|erro| format!("Não deu para abrir {caminho}: {erro}"))?;
    let sessao = estado.trocar_scan(scan);
    let resposta = ScanIniciado {
        sessao: sessao.numero,
        raiz: nome(&sessao.scan.arvore(), Arvore::RAIZ),
    };

    thread::spawn(move || {
        let avisar = |progresso| {
            let evento = EventoScan {
                sessao: sessao.numero,
                progresso,
            };
            let _ = app.emit("scan", evento);
        };
        sessao.scan.executar(INTERVALO, avisar);
        avisar(sessao.scan.progresso());
    });
    Ok(resposta)
}

#[tauri::command(async)]
pub fn pausar_scan(estado: State<Estado>, pausado: bool) -> Resposta<()> {
    estado.sessao()?.scan.pausar(pausado);
    Ok(())
}

#[tauri::command(async)]
pub fn cancelar_scan(estado: State<Estado>) -> Resposta<()> {
    estado.sessao()?.scan.cancelar();
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListaAberta {
    linhas: usize,
    /// Havia mais itens que o máximo mostrado.
    cortada: bool,
    /// Da raiz até a pasta aberta.
    trilha: Vec<Passo>,
    caminho: String,
    tamanho: u64,
    arquivos: u64,
    itens: usize,
    sem_acesso: bool,
}

#[derive(Serialize)]
pub struct Passo {
    id: Id,
    nome: String,
}

/// Monta a lista e a guarda. As linhas são lidas aos poucos por `ler_linhas`.
#[tauri::command(async)]
pub fn abrir_lista(estado: State<Estado>, consulta: Consulta) -> Resposta<ListaAberta> {
    let sessao = estado.sessao()?;
    let arvore = sessao.scan.arvore();
    let linhas = lista::montar(&arvore, &consulta, agora())?;
    let pasta = arvore.no(consulta.pasta);
    let mut trilha: Vec<Passo> = arvore
        .com_ancestrais(consulta.pasta)
        .map(|id| Passo {
            id,
            nome: nome(&arvore, id),
        })
        .collect();
    trilha.reverse();
    let resposta = ListaAberta {
        linhas: linhas.len(),
        cortada: linhas.len() == lista::MAXIMO,
        trilha,
        caminho: caminho(&arvore, consulta.pasta),
        tamanho: pasta.tamanho,
        arquivos: pasta.arquivos,
        itens: pasta.filhos.len(),
        sem_acesso: pasta.sem_acesso,
    };
    drop(arvore);
    *sessao.lista.lock().unwrap() = linhas;
    Ok(resposta)
}

/// O que aparece de um item em qualquer tela.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: Id,
    pub nome: String,
    pub tipo: Tipo,
    /// Só em arquivos, para escolher o ícone.
    pub categoria: Option<&'static str>,
    pub extensao: String,
    pub tamanho: u64,
    pub modificado: i64,
    pub lixo: Option<Explicacao>,
    pub protecao: Protecao,
    pub liberado: bool,
    pub marca: Marca,
}

pub fn item(arvore: &Arvore, selecao: &Selecao, id: Id, agora: i64) -> Item {
    let no = arvore.no(id);
    let arquivo = no.tipo == Tipo::Arquivo;
    let extensao = if arquivo {
        agregacao::extensao(&no.nome)
    } else {
        String::new()
    };
    Item {
        id,
        nome: nome(arvore, id),
        tipo: no.tipo,
        categoria: arquivo.then(|| agregacao::categoria(&extensao)),
        extensao,
        tamanho: no.tamanho,
        modificado: no.ultima_modificacao(),
        lixo: lixo::classificar(arvore, id, agora),
        protecao: protecao::nivel(&arvore.caminho(id)),
        liberado: selecao.liberado(id),
        marca: selecao.marca(arvore, id),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinhaDaLista {
    #[serde(flatten)]
    item: Item,
    nivel: u32,
    /// De 0 a 1, em relação à pasta onde o item está.
    parte: f64,
    tem_filhos: bool,
    /// Nome da pasta onde está, para os resultados de busca.
    pasta: String,
}

#[tauri::command(async)]
pub fn ler_linhas(
    estado: State<Estado>,
    inicio: usize,
    quantidade: usize,
) -> Resposta<Vec<LinhaDaLista>> {
    let sessao = estado.sessao()?;
    let trecho: Vec<lista::Linha> = {
        let lista = sessao.lista.lock().unwrap();
        lista
            .iter()
            .skip(inicio)
            .take(quantidade.min(500))
            .copied()
            .collect()
    };
    let selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    let agora = agora();
    Ok(trecho
        .into_iter()
        .filter(|linha| arvore.existe(linha.id))
        .map(|linha| {
            let no = arvore.no(linha.id);
            let pai = no.pai.unwrap_or(Arvore::RAIZ);
            LinhaDaLista {
                item: item(&arvore, &selecao, linha.id, agora),
                nivel: linha.nivel,
                parte: parte(no.tamanho, arvore.no(pai).tamanho),
                tem_filhos: !no.filhos.is_empty(),
                pasta: caminho(&arvore, pai),
            }
        })
        .collect())
}

/// Em que linha o item está agora: o scan reordena a lista o tempo todo.
#[tauri::command(async)]
pub fn posicao_na_lista(estado: State<Estado>, id: Id) -> Resposta<Option<usize>> {
    let sessao = estado.sessao()?;
    let lista = sessao.lista.lock().unwrap();
    Ok(lista.iter().position(|linha| linha.id == id))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detalhes {
    #[serde(flatten)]
    item: Item,
    caminho: String,
    pasta: String,
    parte_da_pasta: f64,
    arquivos: u64,
    pastas: u64,
    sem_acesso: bool,
    motivo_da_protecao: &'static str,
    maiores: Vec<Pedaco>,
}

#[derive(Serialize)]
pub struct Pedaco {
    id: Id,
    nome: String,
    tamanho: u64,
}

#[tauri::command(async)]
pub fn detalhes(estado: State<Estado>, id: Id) -> Resposta<Detalhes> {
    let sessao = estado.sessao()?;
    let selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    existe(&arvore, id)?;
    let no = arvore.no(id);
    let pai = no.pai.unwrap_or(Arvore::RAIZ);
    let maiores = arvore
        .filhos_por_tamanho(id)
        .into_iter()
        .take(3)
        .filter(|&filho| arvore.no(filho).tamanho > 0)
        .map(|filho| pedaco(&arvore, filho))
        .collect();
    Ok(Detalhes {
        item: item(&arvore, &selecao, id, agora()),
        caminho: caminho(&arvore, id),
        pasta: nome(&arvore, pai),
        parte_da_pasta: parte(no.tamanho, arvore.no(pai).tamanho),
        arquivos: no.arquivos,
        pastas: no.pastas,
        sem_acesso: no.sem_acesso,
        motivo_da_protecao: protecao::motivo(&arvore.caminho(id)),
        maiores,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumo {
    tamanho: u64,
    arquivos: u64,
    tipos: Vec<Fatia>,
    idades: Vec<Fatia>,
    maiores_arquivos: Vec<ArquivoGrande>,
    limpeza: Vec<GrupoDeLixo>,
    pastas_sem_acesso: usize,
}

#[derive(Serialize)]
pub struct ArquivoGrande {
    #[serde(flatten)]
    item: Item,
    pasta: String,
    pai: Id,
}

#[derive(Serialize)]
pub struct GrupoDeLixo {
    tipo: TipoLixo,
    itens: usize,
    tamanho: u64,
    /// Nomes que mais aparecem, como `.next` e `dist`.
    exemplos: Vec<String>,
}

#[tauri::command(async)]
pub fn resumo(estado: State<Estado>) -> Resposta<Resumo> {
    let sessao = estado.sessao()?;
    let selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    let agora = agora();
    let maiores_arquivos = agregacao::maiores_arquivos(&arvore, 5)
        .into_iter()
        .map(|id| {
            let pai = arvore.no(id).pai.unwrap_or(Arvore::RAIZ);
            ArquivoGrande {
                item: item(&arvore, &selecao, id, agora),
                pasta: caminho(&arvore, pai),
                pai,
            }
        })
        .collect();
    Ok(Resumo {
        tamanho: arvore.raiz().tamanho,
        arquivos: arvore.raiz().arquivos,
        tipos: agregacao::por_categoria(&arvore),
        idades: agregacao::por_idade(&arvore, agora),
        maiores_arquivos,
        limpeza: agrupar_lixo(lixo::detectar(&arvore, agora)),
        pastas_sem_acesso: arvore.ids().filter(|&id| arvore.no(id).sem_acesso).count(),
    })
}

fn agrupar_lixo(lixos: Vec<lixo::Lixo>) -> Vec<GrupoDeLixo> {
    let mut grupos: Vec<GrupoDeLixo> = Vec::new();
    for lixo in lixos {
        let tipo = lixo.explicacao.tipo;
        let posicao = grupos.iter().position(|g| g.tipo == tipo);
        let posicao = posicao.unwrap_or_else(|| {
            grupos.push(GrupoDeLixo {
                tipo,
                itens: 0,
                tamanho: 0,
                exemplos: Vec::new(),
            });
            grupos.len() - 1
        });
        let grupo = &mut grupos[posicao];
        grupo.itens += 1;
        grupo.tamanho += lixo.tamanho;
        // A lista vem do maior para o menor, então os primeiros nomes são os que pesam.
        if grupo.exemplos.len() < 3 && !grupo.exemplos.contains(&lixo.nome) {
            grupo.exemplos.push(lixo.nome);
        }
    }
    grupos.retain(|grupo| grupo.tamanho > 0);
    grupos.sort_by_key(|grupo| std::cmp::Reverse(grupo.tamanho));
    grupos
}

#[derive(Serialize)]
pub struct Mapa {
    base: Passo,
    tamanho: u64,
    blocos: Vec<Bloco>,
    /// Soma do que não coube no mapa.
    outros: u64,
}

#[derive(Serialize)]
pub struct Bloco {
    #[serde(flatten)]
    pedaco: Pedaco,
    pai: Id,
    caminho: String,
    pasta: bool,
    #[serde(rename = "doSistema")]
    do_sistema: bool,
}

#[tauri::command(async)]
pub fn mapa(estado: State<Estado>, base: Id) -> Resposta<Mapa> {
    let sessao = estado.sessao()?;
    let arvore = sessao.scan.arvore();
    existe(&arvore, base)?;
    let (ids, outros) = agregacao::mapa(&arvore, base, 14);
    let blocos = ids
        .into_iter()
        .map(|id| Bloco {
            pedaco: pedaco(&arvore, id),
            pai: arvore.no(id).pai.unwrap_or(Arvore::RAIZ),
            caminho: caminho(&arvore, id),
            pasta: arvore.no(id).tipo == Tipo::Pasta,
            do_sistema: protecao::nivel(&arvore.caminho(id)) != Protecao::Livre,
        })
        .collect();
    Ok(Mapa {
        base: Passo {
            id: base,
            nome: nome(&arvore, base),
        },
        tamanho: arvore.no(base).tamanho,
        blocos,
        outros,
    })
}

#[tauri::command(async)]
pub fn pastas_sem_acesso(estado: State<Estado>) -> Resposta<Vec<String>> {
    let sessao = estado.sessao()?;
    let arvore = sessao.scan.arvore();
    Ok(arvore
        .ids()
        .filter(|&id| arvore.no(id).sem_acesso)
        .take(200)
        .map(|id| caminho(&arvore, id))
        .collect())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EventoDuplicados {
    sessao: u32,
    feito: u64,
    total: u64,
    terminou: bool,
}

/// Começa a procurar em segundo plano. Os avisos chegam no evento `duplicados`.
#[tauri::command(async)]
pub fn procurar_duplicados(app: AppHandle, estado: State<Estado>) -> Resposta<()> {
    let sessao = estado.sessao()?;
    if !sessao.scan.terminou() {
        return Err("Espere o scan terminar para procurar duplicados".into());
    }
    if sessao.procurando.swap(true, Relaxed) {
        return Ok(());
    }
    sessao.cancelar_duplicados.store(false, Relaxed);
    let candidatos = duplicados::candidatos(&sessao.scan.arvore(), MENOR_DUPLICADO, agora());

    thread::spawn(move || {
        let avisar = |feito, total, terminou| {
            let evento = EventoDuplicados {
                sessao: sessao.numero,
                feito,
                total,
                terminou,
            };
            let _ = app.emit("duplicados", evento);
        };
        // Várias threads avisam ao mesmo tempo; no máximo um evento a cada 200 ms.
        let ultimo = Mutex::new(Instant::now());
        let grupos =
            duplicados::procurar(candidatos, &sessao.cancelar_duplicados, |feito, total| {
                let mut ultimo = ultimo.lock().unwrap();
                if ultimo.elapsed() > Duration::from_millis(200) {
                    *ultimo = Instant::now();
                    avisar(feito, total, false);
                }
            });
        if !sessao.cancelar_duplicados.load(Relaxed) {
            *sessao.duplicados.lock().unwrap() = Some(grupos);
        }
        sessao.procurando.store(false, Relaxed);
        avisar(0, 0, true);
    });
    Ok(())
}

#[tauri::command(async)]
pub fn cancelar_duplicados(estado: State<Estado>) -> Resposta<()> {
    let sessao = estado.sessao()?;
    sessao.cancelar_duplicados.store(true, Relaxed);
    Ok(())
}

#[derive(Serialize)]
pub struct Duplicados {
    grupos: Vec<GrupoNaTela>,
    /// Pode ser maior que a lista, que para em 2.000.
    total: usize,
    desperdicio: u64,
}

#[derive(Serialize)]
pub struct GrupoNaTela {
    /// Posição no resultado; identifica o grupo nos outros comandos.
    indice: usize,
    tamanho: u64,
    copias: Vec<CopiaNaTela>,
}

#[derive(Serialize)]
pub struct CopiaNaTela {
    #[serde(flatten)]
    item: Item,
    pasta: String,
    criado: i64,
}

/// `None` se a busca ainda não foi feita. Cópias já limpas não aparecem.
#[tauri::command(async)]
pub fn grupos_duplicados(estado: State<Estado>) -> Resposta<Option<Duplicados>> {
    let sessao = estado.sessao()?;
    let selecao = sessao.selecao.lock().unwrap();
    let arvore = sessao.scan.arvore();
    let duplicados = sessao.duplicados.lock().unwrap();
    let Some(grupos) = duplicados.as_ref() else {
        return Ok(None);
    };
    let agora = agora();
    let mut resposta = Duplicados {
        grupos: Vec::new(),
        total: 0,
        desperdicio: 0,
    };
    for (indice, grupo) in grupos.iter().enumerate() {
        let vivas: Vec<_> = grupo
            .copias
            .iter()
            .filter(|copia| arvore.existe(copia.id))
            .collect();
        if vivas.len() < 2 {
            continue;
        }
        resposta.total += 1;
        resposta.desperdicio += grupo.tamanho * (vivas.len() as u64 - 1);
        if resposta.grupos.len() < MAXIMO_DE_GRUPOS {
            let copias = vivas
                .into_iter()
                .map(|copia| CopiaNaTela {
                    item: item(&arvore, &selecao, copia.id, agora),
                    pasta: pasta_de(&arvore, copia.id),
                    criado: copia.criado,
                })
                .collect();
            resposta.grupos.push(GrupoNaTela {
                indice,
                tamanho: grupo.tamanho,
                copias,
            });
        }
    }
    Ok(Some(resposta))
}

pub fn existe(arvore: &Arvore, id: Id) -> Resposta<()> {
    if arvore.existe(id) {
        Ok(())
    } else {
        Err("Este item não está mais aqui".into())
    }
}

/// Na raiz é o caminho inteiro, sem a barra do fim: `C:` ou `C:\Repos`.
pub fn nome(arvore: &Arvore, id: Id) -> String {
    let nome = arvore.no(id).nome.to_string_lossy();
    nome.trim_end_matches('\\').to_string()
}

pub fn caminho(arvore: &Arvore, id: Id) -> String {
    arvore.caminho(id).to_string_lossy().into_owned()
}

pub fn pasta_de(arvore: &Arvore, id: Id) -> String {
    caminho(arvore, arvore.no(id).pai.unwrap_or(Arvore::RAIZ))
}

fn pedaco(arvore: &Arvore, id: Id) -> Pedaco {
    Pedaco {
        id,
        nome: nome(arvore, id),
        tamanho: arvore.no(id).tamanho,
    }
}

fn parte(tamanho: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        tamanho as f64 / total as f64
    }
}
