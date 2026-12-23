//! Testes do motor com árvores de arquivos criadas numa pasta temporária.

use std::fs::{self, File};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use motor::scan::segundos;
use motor::{agregacao, lixo, Arvore, Id, Scan, Situacao, Tipo};
use tempfile::TempDir;

const DIA: u64 = 24 * 60 * 60;

fn criar(base: &Path, caminho: &str, tamanho: usize) {
    let completo = base.join(caminho);
    fs::create_dir_all(completo.parent().unwrap()).unwrap();
    fs::write(completo, vec![0u8; tamanho]).unwrap();
}

fn envelhecer(base: &Path, caminho: &str, dias: u64) {
    let data = SystemTime::now() - Duration::from_secs(dias * DIA);
    let arquivo = File::options()
        .write(true)
        .open(base.join(caminho))
        .unwrap();
    arquivo.set_modified(data).unwrap();
}

fn agora() -> i64 {
    segundos(SystemTime::now())
}

fn escanear(pasta: &Path) -> Scan {
    let scan = Scan::novo(pasta).unwrap();
    scan.executar(Duration::from_secs(1), |_| {});
    scan
}

fn achar(arvore: &Arvore, caminho: &Path) -> Id {
    // A pasta temporária pode vir com o nome curto do Windows (`RUNNER~1`), e o scan usa o
    // completo. Só o pai é resolvido, para uma junction não virar o destino dela.
    let pai = caminho.parent().unwrap().canonicalize().unwrap();
    let caminho = pai.join(caminho.file_name().unwrap());
    let caminho = caminho.to_string_lossy().replace(r"\\?\", "");
    let caminho = Path::new(&caminho);
    arvore
        .ids()
        .find(|&id| arvore.caminho(id) == caminho)
        .unwrap_or_else(|| panic!("{} não está na árvore", caminho.display()))
}

#[test]
fn soma_totais_de_cada_pasta() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "a/um.txt", 100);
    criar(dir.path(), "a/b/dois.txt", 250);
    criar(dir.path(), "tres.txt", 7);
    fs::create_dir(dir.path().join("vazia")).unwrap();

    let scan = escanear(dir.path());
    let arvore = scan.arvore();
    let raiz = arvore.raiz();
    assert_eq!((raiz.tamanho, raiz.arquivos, raiz.pastas), (357, 3, 3));

    let a = arvore.no(achar(&arvore, &dir.path().join("a")));
    assert_eq!((a.tamanho, a.arquivos, a.pastas), (350, 2, 1));

    let nomes: Vec<_> = arvore
        .filhos_por_tamanho(Arvore::RAIZ)
        .into_iter()
        .map(|id| arvore.no(id).nome.to_string_lossy().into_owned())
        .collect();
    assert_eq!(nomes, ["a", "tres.txt", "vazia"]);
    assert_eq!(scan.progresso().situacao, Situacao::Concluido);
}

#[test]
fn soma_certo_com_muitas_pastas_em_paralelo() {
    let dir = TempDir::new().unwrap();
    for pasta in 0..100 {
        for arquivo in 0..10 {
            criar(dir.path(), &format!("p{pasta}/s/f{arquivo}"), pasta);
        }
    }
    let scan = escanear(dir.path());
    let arvore = scan.arvore();
    let raiz = arvore.raiz();
    assert_eq!(
        (raiz.tamanho, raiz.arquivos, raiz.pastas),
        (49_500, 1000, 200)
    );
}

#[test]
fn pasta_usa_a_data_do_arquivo_mais_recente() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "p/velho", 1);
    criar(dir.path(), "p/sub/novo", 1);
    envelhecer(dir.path(), "p/velho", 400);
    envelhecer(dir.path(), "p/sub/novo", 10);

    let scan = escanear(dir.path());
    let arvore = scan.arvore();
    let pasta = arvore.no(achar(&arvore, &dir.path().join("p")));
    let dias = (segundos(SystemTime::now()) - pasta.ultima_modificacao()) / DIA as i64;
    assert_eq!(dias, 10);
}

#[test]
fn agrega_maiores_tipos_e_idade() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "filme.MP4", 1000);
    criar(dir.path(), "x/outro.mp4", 500);
    criar(dir.path(), "x/nota.txt", 10);
    criar(dir.path(), "LEIAME", 1);
    envelhecer(dir.path(), "filme.MP4", 800);
    envelhecer(dir.path(), "x/nota.txt", 100);

    let scan = escanear(dir.path());
    let arvore = scan.arvore();

    let maiores: Vec<u64> = agregacao::maiores_arquivos(&arvore, 2)
        .into_iter()
        .map(|id| arvore.no(id).tamanho)
        .collect();
    assert_eq!(maiores, [1000, 500]);

    let extensoes = agregacao::por_extensao(&arvore);
    assert_eq!(
        (extensoes[0].nome.as_str(), extensoes[0].tamanho),
        ("mp4", 1500)
    );
    assert_eq!(extensoes[2].nome, "");
    assert_eq!(agregacao::por_categoria(&arvore)[0].nome, "Vídeo");

    let idade = agregacao::por_idade(&arvore, segundos(SystemTime::now()));
    let tamanhos: Vec<u64> = idade.iter().map(|f| f.tamanho).collect();
    assert_eq!(tamanhos, [501, 10, 0, 0, 1000]);
}

#[test]
fn lixo_exige_prova_e_nao_conta_duas_vezes() {
    let dir = TempDir::new().unwrap();
    let base = dir.path();
    // A pasta temporária fica dentro de AppData, onde as regras não valem de propósito.
    // Por isso a árvore é montada à mão, com uma raiz neutra.
    criar(base, "web/package.json", 1);
    criar(base, "web/node_modules/x/index.js", 100);
    criar(base, "web/node_modules/x/package.json", 1);
    criar(base, "web/node_modules/x/node_modules/y/index.js", 50);
    criar(base, "web/.next/cache", 30);
    criar(base, "api/Api.csproj", 1);
    criar(base, "api/bin/api.dll", 20);
    criar(base, "api/obj/api.cache", 5);
    criar(base, "scripts/bin/importante.sh", 9);
    criar(base, "fotos/dist/ferias.jpg", 9);
    criar(base, ".vscode/extensions/ext/package.json", 1);
    criar(base, ".vscode/extensions/ext/node_modules/z.js", 9);

    let arvore = copiar_com_raiz(base, raiz_neutra());
    let achados = lixo::detectar(&arvore, agora());
    let resumo: Vec<_> = achados
        .iter()
        .map(|l| (l.nome.as_str(), l.tamanho))
        .collect();
    assert_eq!(
        resumo,
        [
            ("node_modules", 151),
            (".next", 30),
            ("bin", 20),
            ("obj", 5)
        ]
    );
    assert_eq!(lixo::total(&achados), 206);
}

#[test]
fn reconhece_cache_global_dentro_de_appdata() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "eu/AppData/Local/npm-cache/pacote", 40);
    criar(dir.path(), "eu/AppData/Local/App/package.json", 1);
    criar(dir.path(), "eu/AppData/Local/App/node_modules/a.js", 9);

    let arvore = copiar_com_raiz(dir.path(), raiz_neutra());
    let achados = lixo::detectar(&arvore, agora());
    assert_eq!(achados.len(), 1);
    assert_eq!(achados[0].nome, "npm-cache");
}

#[cfg(windows)]
#[test]
fn nao_oferece_limpeza_em_pasta_protegida() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "Program Files/App/package.json", 1);
    criar(dir.path(), "Program Files/App/node_modules/a.js", 9);
    let arvore = copiar_com_raiz(dir.path(), r"C:\");
    assert!(lixo::detectar(&arvore, agora()).is_empty());
}

fn raiz_neutra() -> &'static str {
    if cfg!(windows) {
        r"C:\projetos"
    } else {
        "/projetos"
    }
}

/// Escaneia `origem` e refaz a mesma árvore como se ela estivesse em `raiz`.
fn copiar_com_raiz(origem: &Path, raiz: &str) -> Arvore {
    let scan = escanear(origem);
    let original = scan.arvore();
    let mut copia = Arvore::nova(Path::new(raiz));
    let mut pendentes = vec![(Arvore::RAIZ, Arvore::RAIZ)];
    while let Some((de, para)) = pendentes.pop() {
        let filhos = original.no(de).filhos.clone();
        let entradas = filhos
            .iter()
            .map(|&id| original.no(id))
            .map(|no| motor::arvore::Entrada {
                nome: no.nome.clone(),
                tipo: no.tipo,
                tamanho: if no.tipo == Tipo::Arquivo {
                    no.tamanho
                } else {
                    0
                },
                modificado: no.ultima_modificacao(),
            })
            .collect();
        let primeiro = copia.inserir_filhos(para, entradas);
        pendentes.extend(filhos.into_iter().zip(primeiro..));
    }
    copia
}

#[test]
fn cancelar_interrompe_o_scan() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "a/b/c.txt", 10);
    let scan = Scan::novo(dir.path()).unwrap();
    scan.cancelar();
    scan.executar(Duration::from_secs(1), |_| {});
    assert_eq!(scan.progresso().situacao, Situacao::Cancelado);
    assert_eq!(scan.arvore().raiz().arquivos, 0);
}

#[test]
fn pausa_informa_progresso_e_depois_continua() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "a/b/c.txt", 10);
    let scan = Scan::novo(dir.path()).unwrap();
    scan.pausar(true);
    let avisos = AtomicU32::new(0);
    // O scan só termina porque o próprio aviso de progresso tira a pausa.
    scan.executar(Duration::from_millis(20), |p| {
        if avisos.fetch_add(1, Ordering::Relaxed) == 0 {
            assert_eq!((p.situacao, p.arquivos), (Situacao::Pausado, 0));
        }
        scan.pausar(false);
    });
    assert!(avisos.load(Ordering::Relaxed) >= 1);
    assert_eq!(scan.arvore().raiz().arquivos, 1);
}

#[test]
fn recusa_pasta_inexistente_e_arquivo() {
    let dir = TempDir::new().unwrap();
    criar(dir.path(), "arquivo", 1);
    assert!(Scan::novo(&dir.path().join("nada")).is_err());
    assert!(Scan::novo(&dir.path().join("arquivo")).is_err());
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::process::Command;

    fn rodar(programa: &str, args: &[&str]) {
        let saida = Command::new(programa).args(args).output().unwrap();
        assert!(saida.status.success(), "{programa} {args:?} falhou");
    }

    #[test]
    fn junction_nao_entra_em_volta_nem_conta_duas_vezes() {
        let dir = TempDir::new().unwrap();
        criar(dir.path(), "real/dados.bin", 100);
        let volta = dir.path().join("real").join("volta");
        let copia = dir.path().join("copia");
        let raiz = dir.path().to_str().unwrap();
        let real = dir.path().join("real");
        rodar(
            "cmd",
            &["/c", "mklink", "/J", volta.to_str().unwrap(), raiz],
        );
        rodar(
            "cmd",
            &[
                "/c",
                "mklink",
                "/J",
                copia.to_str().unwrap(),
                real.to_str().unwrap(),
            ],
        );

        let scan = escanear(dir.path());
        let arvore = scan.arvore();
        let total = arvore.raiz();
        assert_eq!((total.tamanho, total.arquivos, total.pastas), (100, 1, 1));
        assert_eq!(arvore.no(achar(&arvore, &copia)).tipo, Tipo::Link);
    }

    #[test]
    fn permissao_negada_marca_a_pasta_e_segue() {
        let dir = TempDir::new().unwrap();
        criar(dir.path(), "fechada/segredo", 100);
        criar(dir.path(), "aberta/ok", 30);
        let fechada = dir.path().join("fechada");
        let caminho = fechada.to_str().unwrap();
        // S-1-1-0 é o grupo "Todos", que tem nome diferente em cada idioma do Windows.
        rodar("icacls", &[caminho, "/deny", "*S-1-1-0:(RD)"]);
        let scan = escanear(dir.path());
        rodar("icacls", &[caminho, "/remove:d", "*S-1-1-0"]);

        let arvore = scan.arvore();
        assert_eq!(arvore.raiz().tamanho, 30);
        assert!(arvore.no(achar(&arvore, &fechada)).sem_acesso);
        assert!(!arvore.raiz().sem_acesso);
    }

    #[test]
    fn le_caminho_longo_e_nome_terminado_em_ponto() {
        let dir = TempDir::new().unwrap();
        // canonicalize devolve o formato \\?\, que permite criar esses nomes.
        let base = fs::canonicalize(dir.path()).unwrap();
        let mut longo = base.clone();
        for _ in 0..12 {
            longo.push("pasta-com-nome-bem-comprido");
        }
        criar(&longo, "fundo.txt", 40);
        criar(&base.join("nome"), "a", 1);
        criar(&base.join("nome."), "b", 2);

        let scan = escanear(dir.path());
        assert_eq!(scan.arvore().raiz().tamanho, 43);
        drop(scan);
        // A limpeza automática do TempDir não alcança "nome.", então apagamos aqui.
        fs::remove_dir_all(base.join("nome.")).unwrap();
    }
}

#[cfg(windows)]
#[test]
fn relatorio_separa_jogos_e_soma_o_total() {
    use motor::programas::{jogo_da_steam, Uso};
    use motor::relatorio::{montar, Grupo};

    let dir = TempDir::new().unwrap();
    criar(dir.path(), "steamapps/common/Jogo/dados.bin", 3000);
    criar(dir.path(), "steamapps/common/Novo/dados.bin", 500);
    criar(dir.path(), "app/package.json", 10);
    criar(dir.path(), "app/node_modules/x.js", 200);
    criar(dir.path(), "app/.git/HEAD", 5);
    let downloads = "Users/ana/Downloads";
    for (nome, tamanho, dias) in [
        ("setup.exe", 70, 40),
        ("novo.exe", 60, 2),
        ("velho.zip", 50, 200),
        ("recente.zip", 40, 90),
    ] {
        criar(dir.path(), &format!("{downloads}/{nome}"), tamanho);
        envelhecer(dir.path(), &format!("{downloads}/{nome}"), dias);
    }
    let texto = |id: u32, nome: &str, data: u32| {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{nome}\"\n\
             \t\"installdir\"\t\t\"{nome}\"\n\t\"LastPlayed\"\t\t\"{data}\"\n}}"
        )
    };
    let raiz = r"C:\";
    let biblioteca = Path::new(raiz).join("steamapps");
    let ler = |texto: String| jogo_da_steam(&texto, &biblioteca);
    let programas = vec![
        ler(texto(730, "jogo", 1_776_485_446)).unwrap(),
        ler(texto(10, "Novo", 0)).unwrap(),
    ];
    assert_eq!(programas[0].uso, Uso::Em(1_776_485_446));
    assert_eq!(programas[1].uso, Uso::Nunca);
    assert!(ler(texto(228_980, "Steamworks Common", 0)).is_none());

    let arvore = copiar_com_raiz(dir.path(), raiz);
    let relatorio = montar(&arvore, &programas, agora());
    // A pasta está como "Jogo" no disco e "jogo" na Steam.
    let tamanhos: Vec<u64> = relatorio.jogos.iter().map(|jogo| jogo.tamanho).collect();
    assert_eq!(tamanhos, [3000, 500]);
    assert!(relatorio.jogos[1].nunca_aberto);
    assert_eq!(relatorio.recriavel.tamanho, 200);
    assert_eq!(relatorio.instaladores.tamanho, 70);
    assert_eq!(relatorio.downloads_parados.tamanho, 50);

    // Escolher a própria pasta Downloads tem que dar as mesmas sugestões.
    let pasta = dir.path().join(downloads);
    let so_downloads = copiar_com_raiz(&pasta, r"C:\Users\ana\Downloads");
    let da_pasta = montar(&so_downloads, &[], agora());
    assert_eq!(da_pasta.instaladores.tamanho, 70);
    assert_eq!(da_pasta.downloads_parados.tamanho, 50);
    let soma: u64 = relatorio.partes.iter().map(|parte| parte.tamanho).sum();
    assert_eq!(soma, arvore.raiz().tamanho);
    assert_eq!(relatorio.partes[0].grupo, Grupo::Jogos);
}

#[cfg(windows)]
#[test]
fn relatorio_nao_confunde_a_pasta_da_loja_com_um_jogo() {
    use motor::arvore::Entrada;
    use motor::programas::{Programa, Uso};
    use motor::relatorio::montar;

    const GB: u64 = 1024 * 1024 * 1024;
    // Montada à mão para ter arquivos de vários GB sem ocupar o disco.
    let mut arvore = Arvore::nova(Path::new(r"D:\"));
    let mut inserir = |pai: Id, itens: &[(&str, Tipo, u64)]| {
        let entradas = itens.iter().map(|&(nome, tipo, tamanho)| Entrada {
            nome: nome.into(),
            tipo,
            tamanho,
            modificado: agora(),
        });
        arvore.inserir_filhos(pai, entradas.collect())
    };
    use Tipo::{Arquivo, Pasta};
    let nomes = [
        ("Loja", Pasta, 0),
        ("Copiado", Pasta, 0),
        ("Pacote", Pasta, 0),
    ];
    let loja = inserir(Arvore::RAIZ, &nomes);
    let (copiado, pacote) = (loja + 1, loja + 2);
    let conhecido = inserir(loja, &[("Conhecido", Pasta, 0), ("loja.exe", Arquivo, 1)]);
    inserir(conhecido, &[("dados.pak", Arquivo, 9 * GB)]);
    let dentro = inserir(copiado, &[("Game", Pasta, 0)]);
    let jogo = [("jogo.exe", Arquivo, 1), ("dados.bdt", Arquivo, 5 * GB)];
    inserir(dentro, &jogo);
    let dados = [("setup.exe", Arquivo, 1), ("dados-1.bin", Arquivo, 3 * GB)];
    inserir(pacote, &dados);

    let programas = [Programa {
        chave: "steam:1".into(),
        nome: "Conhecido".into(),
        pasta: r"D:\Loja\Conhecido".into(),
        jogo: true,
        uso: Uso::Desconhecido,
    }];
    let relatorio = montar(&arvore, &programas, agora());
    let jogos: Vec<&str> = relatorio.jogos.iter().map(|j| j.nome.as_str()).collect();
    assert_eq!(jogos, ["Conhecido", "Copiado"]);
    assert_eq!(relatorio.instaladores_de_jogos.ids, [pacote]);
}
