//! Lista, seleção, duplicados e limpeza. Os testes da Lixeira usam a Lixeira de verdade,
//! mas só com arquivos criados aqui, e trazem tudo de volta.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use motor::lista::{self, Campo, Consulta};
use motor::selecao::{Marca, Selecao};
use motor::{duplicados, limpeza, Arvore, Id, Scan};
use tempfile::TempDir;

fn criar(base: &Path, caminho: &str, conteudo: &[u8]) {
    let completo = base.join(caminho);
    fs::create_dir_all(completo.parent().unwrap()).unwrap();
    fs::write(completo, conteudo).unwrap();
}

/// Pasta temporária e o caminho real dela, que é o que o scan usa.
fn pasta() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let real = Scan::novo(dir.path())
        .unwrap()
        .arvore()
        .caminho(Arvore::RAIZ);
    (dir, real)
}

fn escanear(pasta: &Path) -> Scan {
    let scan = Scan::novo(pasta).unwrap();
    scan.executar(Duration::from_secs(1), |_| {});
    scan
}

fn achar(arvore: &Arvore, nome: &str) -> Id {
    arvore
        .ids()
        .find(|&id| arvore.no(id).nome.to_str() == Some(nome))
        .unwrap()
}

fn nomes(arvore: &Arvore, consulta: &Consulta) -> Vec<(String, u32)> {
    lista::montar(arvore, consulta, 0)
        .unwrap()
        .into_iter()
        .map(|l| (arvore.no(l.id).nome.to_string_lossy().into_owned(), l.nivel))
        .collect()
}

#[test]
fn lista_expande_ordena_e_busca() {
    let (_dir, base) = pasta();
    criar(&base, "a/pequeno.txt", &[0; 10]);
    criar(&base, "a/Grande.mp4", &[0; 3000]);
    criar(&base, "b.txt", &[0; 500]);
    let scan = escanear(&base);
    let arvore = scan.arvore();
    let mut consulta = Consulta {
        pasta: Arvore::RAIZ,
        expandidas: HashSet::from([achar(&arvore, "a")]),
        campo: Campo::Tamanho,
        crescente: false,
        busca: String::new(),
    };
    let esperado = [
        ("a", 0),
        ("Grande.mp4", 1),
        ("pequeno.txt", 1),
        ("b.txt", 0),
    ];
    assert_eq!(
        nomes(&arvore, &consulta),
        esperado.map(|(nome, nivel)| (nome.to_string(), nivel))
    );

    consulta.campo = Campo::Nome;
    consulta.crescente = true;
    consulta.busca = "size>100b ext:mp4,txt".into();
    assert_eq!(
        nomes(&arvore, &consulta),
        [("b.txt".to_string(), 0), ("Grande.mp4".to_string(), 0)]
    );
    consulta.busca = "size>muito".into();
    assert!(lista::montar(&arvore, &consulta, 0).is_err());
}

#[test]
fn marcar_pasta_absorve_o_que_ha_dentro() {
    let (_dir, base) = pasta();
    criar(&base, "a/b/um", &[0; 10]);
    criar(&base, "a/dois", &[0; 5]);
    let scan = escanear(&base);
    let arvore = scan.arvore();
    let (a, b, um) = (
        achar(&arvore, "a"),
        achar(&arvore, "b"),
        achar(&arvore, "um"),
    );

    let mut selecao = Selecao::default();
    selecao.marcar(&arvore, [Arvore::RAIZ, um, b]);
    assert_eq!(selecao.itens(&arvore), [b]);
    selecao.marcar(&arvore, [a]);
    selecao.marcar(&arvore, [um]);
    let total = selecao.total(&arvore);
    assert_eq!((total.itens, total.arquivos, total.tamanho), (1, 2, 15));
    assert_eq!(selecao.marca(&arvore, um), Marca::Herdada);
    selecao.desmarcar([a]);
    assert_eq!(selecao.total(&arvore).itens, 0);
}

#[cfg(windows)]
#[test]
fn protegido_exige_o_nome_e_bloqueado_nunca_entra() {
    use motor::arvore::Entrada;
    use motor::Tipo;
    let entrada = |nome: &str| Entrada {
        nome: nome.into(),
        tipo: Tipo::Pasta,
        tamanho: 0,
        modificado: 0,
    };
    let mut arvore = Arvore::nova(Path::new(r"C:\"));
    let windows = arvore.inserir_filhos(Arvore::RAIZ, vec![entrada("Windows")]);
    let temp = arvore.inserir_filhos(windows, vec![entrada("Temp")]);

    let mut selecao = Selecao::default();
    selecao.marcar(&arvore, [windows, temp]);
    assert!(selecao.itens(&arvore).is_empty());
    assert!(selecao.liberar(&arvore, temp, "temp").is_err());
    assert!(selecao.liberar(&arvore, windows, "Windows").is_err());
    selecao.liberar(&arvore, temp, "Temp").unwrap();
    selecao.marcar(&arvore, [windows, temp]);
    assert_eq!(selecao.itens(&arvore), [temp]);
}

#[test]
fn remover_e_restaurar_acertam_os_totais() {
    let (_dir, base) = pasta();
    criar(&base, "a/b/um", &[0; 10]);
    criar(&base, "a/dois", &[0; 5]);
    let scan = escanear(&base);
    let resumo = |scan: &Scan| {
        let arvore = scan.arvore();
        let raiz = arvore.raiz();
        (
            raiz.tamanho,
            raiz.arquivos,
            raiz.pastas,
            arvore.ids().count(),
        )
    };
    let b = achar(&scan.arvore(), "b");
    let um = achar(&scan.arvore(), "um");
    let antes = resumo(&scan);
    assert_eq!(antes, (15, 2, 2, 5));

    scan.alterar_arvore(|arvore| arvore.remover(b));
    assert_eq!(resumo(&scan), (5, 1, 1, 3));
    assert!(!scan.arvore().existe(um));
    scan.alterar_arvore(|arvore| arvore.restaurar(b));
    assert_eq!(resumo(&scan), antes);
    assert!(scan.arvore().existe(um));
}

/// Refaz a árvore numa raiz neutra: a pasta temporária fica em AppData, que a busca ignora.
fn candidatos_de(base: &Path, nomes: &[&str]) -> Vec<duplicados::Candidato> {
    let scan = escanear(base);
    let arvore = scan.arvore();
    nomes
        .iter()
        .map(|nome| achar(&arvore, nome))
        .map(|id| duplicados::Candidato {
            id,
            caminho: arvore.caminho(id),
            tamanho: arvore.no(id).tamanho,
        })
        .collect()
}

#[test]
fn duplicados_exigem_conteudo_identico() {
    let (_dir, base) = pasta();
    let original = vec![7u8; 200_000];
    // Mesmo tamanho e mesma amostra (começo, meio e fim), mas um byte diferente entre elas.
    let mut quase = original.clone();
    quase[50_000] = 1;
    criar(&base, "x/original", &original);
    std::thread::sleep(Duration::from_millis(1100));
    criar(&base, "copia", &original);
    criar(&base, "quase", &quase);
    criar(&base, "outro-tamanho", &original[1..]);
    fs::hard_link(base.join("copia"), base.join("atalho")).unwrap();

    let nomes = ["copia", "original", "quase", "outro-tamanho", "atalho"];
    let candidatos = candidatos_de(&base, &nomes);
    let original_id = candidatos[1].id;
    let grupos = duplicados::procurar(candidatos.clone(), &AtomicBool::new(false), |_, _| {});
    assert_eq!(grupos.len(), 1);
    assert_eq!(grupos[0].copias.len(), 2, "hardlink não é cópia");
    assert_eq!(
        grupos[0].copias[0].id, original_id,
        "a mais antiga vem primeiro"
    );
    assert_eq!(grupos[0].desperdicio(), 200_000);

    let cancelado = AtomicBool::new(true);
    assert!(duplicados::procurar(candidatos, &cancelado, |_, _| {}).is_empty());
}

#[test]
fn candidatos_ignoram_pastas_de_programa() {
    let (_dir, base) = pasta();
    criar(&base, "pasta/.git/objeto", &[1; 10]);
    criar(&base, "pasta/foto", &[1; 10]);
    criar(&base, "pasta/minusculo", &[1; 2]);
    let scan = escanear(&base.join("pasta"));
    let lista = duplicados::candidatos(&scan.arvore(), 5, 0);
    // A raiz fica em AppData, mas a regra olha pasta por pasta a partir dela.
    let nomes: Vec<_> = lista
        .iter()
        .map(|c| c.caminho.file_name().unwrap())
        .collect();
    assert_eq!(nomes, ["foto"]);
}

#[test]
fn validar_recusa_o_que_mudou_desde_o_scan() {
    let (_dir, base) = pasta();
    for nome in ["igual", "mudou", "sumiu", "solto"] {
        criar(&base, &format!("p/{nome}"), &[0; 10]);
    }
    let scan = escanear(&base);
    let arvore = scan.arvore();
    let id = |nome| achar(&arvore, nome);
    let mut selecao = Selecao::default();
    selecao.marcar(&arvore, ["igual", "mudou", "sumiu"].map(id));
    fs::write(base.join("p/mudou"), [0; 11]).unwrap();
    fs::remove_file(base.join("p/sumiu")).unwrap();

    let validar = |nome| limpeza::validar(&arvore, &selecao, id(nome));
    assert_eq!(validar("igual").unwrap(), base.join("p").join("igual"));
    assert!(validar("mudou").unwrap_err().contains("mudou"));
    assert!(validar("sumiu").unwrap_err().contains("não está mais lá"));
    assert!(validar("solto").unwrap_err().contains("não está liberado"));
}

#[cfg(windows)]
#[test]
fn validar_recusa_pasta_trocada_por_junction() {
    let (_dir, base) = pasta();
    criar(&base, "p/dados", &[0; 10]);
    criar(&base, "outra/dados", &[0; 10]);
    let scan = escanear(&base);
    let arvore = scan.arvore();
    let p = achar(&arvore, "p");
    let dados = arvore.no(p).filhos[0];
    let mut selecao = Selecao::default();
    selecao.marcar(&arvore, [dados]);
    assert!(limpeza::validar(&arvore, &selecao, dados).is_ok());

    fs::rename(base.join("p"), base.join("guardada")).unwrap();
    let saida = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([base.join("p"), base.join("outra")])
        .output()
        .unwrap();
    assert!(saida.status.success());
    let erro = limpeza::validar(&arvore, &selecao, dados).unwrap_err();
    assert!(erro.contains("mudou de lugar"), "{erro}");
}

#[cfg(windows)]
mod lixeira {
    use super::*;
    use motor::{disco, lixeira};

    #[test]
    fn move_para_a_lixeira_e_traz_de_volta() {
        let (_dir, base) = pasta();
        criar(&base, "pasta/sub/dados.txt", b"conteudo");
        criar(&base, "acentuação e espaço.txt", b"outro");
        for nome in ["pasta", "acentuação e espaço.txt"] {
            let caminho = base.join(nome);
            let movido = lixeira::mover(&caminho).unwrap();
            assert!(!caminho.exists());
            lixeira::restaurar(&movido).unwrap();
            assert!(caminho.exists());
            // O segundo desfazer do mesmo item não pode estragar nada.
            assert!(lixeira::restaurar(&movido).is_err());
        }
        let dados = fs::read(base.join("pasta/sub/dados.txt")).unwrap();
        assert_eq!(dados, b"conteudo");
    }

    #[test]
    fn restaurar_nao_substitui_arquivo_novo() {
        let (_dir, base) = pasta();
        criar(&base, "nota.txt", b"antiga");
        let caminho = base.join("nota.txt");
        let movido = lixeira::mover(&caminho).unwrap();
        fs::write(&caminho, b"nova").unwrap();
        assert!(lixeira::restaurar(&movido)
            .unwrap_err()
            .contains("já existe"));
        assert_eq!(fs::read(&caminho).unwrap(), b"nova");

        fs::remove_file(&caminho).unwrap();
        lixeira::restaurar(&movido).unwrap();
        assert_eq!(fs::read(&caminho).unwrap(), b"antiga");
    }

    #[test]
    fn arquivo_em_uso_fica_onde_estava() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_dir, base) = pasta();
        criar(&base, "aberto.txt", b"x");
        let caminho = base.join("aberto.txt");
        let _aberto = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(&caminho)
            .unwrap();
        assert!(lixeira::mover(&caminho).is_err());
        assert!(caminho.symlink_metadata().is_ok());
    }

    /// Precisa de uma pasta de rede, onde o Windows apagaria de vez. Para rodar:
    /// `$env:BAGUNCINHA_PASTA_SEM_LIXEIRA = "\\servidor\pasta"; cargo test -- --ignored`
    #[test]
    #[ignore]
    fn sem_lixeira_o_item_fica_onde_estava() {
        let pasta = std::env::var("BAGUNCINHA_PASTA_SEM_LIXEIRA").unwrap();
        let caminho = Path::new(&pasta).join("baguncinha-teste.txt");
        fs::write(&caminho, b"x").unwrap();
        let resultado = lixeira::mover(&caminho);
        let sobrou = caminho.exists();
        let _ = fs::remove_file(&caminho);
        assert!(resultado.unwrap_err().contains("não cabe na Lixeira"));
        assert!(sobrou);
        assert!(lixeira::consultar(&pasta).is_err());
    }

    #[test]
    fn le_disco_e_limite_da_lixeira() {
        let raiz = disco::raiz_do_disco(&std::env::temp_dir()).unwrap();
        assert!(disco::listar()
            .iter()
            .any(|d| d.raiz == raiz && d.total > 0));
        let lixeira = lixeira::consultar(&raiz).unwrap();
        assert!(lixeira.limite > 0);
    }
}
