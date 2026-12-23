//! Uso: baguncinha-cli scan <pasta> [--top 20] [--json]

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use motor::{agregacao, lixo, scan, Arvore, Id, Scan};
use serde_json::json;

struct Opcoes {
    pasta: PathBuf,
    top: usize,
    json: bool,
}

fn main() -> ExitCode {
    let Some(opcoes) = ler_opcoes() else {
        eprintln!("Uso: baguncinha-cli scan <pasta> [--top 20] [--json]");
        return ExitCode::from(2);
    };
    let scan = match Scan::novo(&opcoes.pasta) {
        Ok(scan) => scan,
        Err(erro) => {
            eprintln!("Não deu para abrir {}: {erro}", opcoes.pasta.display());
            return ExitCode::FAILURE;
        }
    };

    let inicio = Instant::now();
    // O progresso vai para stderr, para não sujar o JSON de quem redireciona a saída.
    scan.executar(Duration::from_millis(500), |p| {
        eprintln!("{} arquivos, {}", p.arquivos, tamanho(p.tamanho));
    });
    let tempo = inicio.elapsed();

    let arvore = scan.arvore();
    if opcoes.json {
        println!("{:#}", relatorio_json(&arvore, opcoes.top, tempo));
    } else {
        relatorio_texto(&arvore, opcoes.top, tempo);
    }
    ExitCode::SUCCESS
}

fn ler_opcoes() -> Option<Opcoes> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "scan" {
        return None;
    }
    let mut opcoes = Opcoes {
        pasta: args.next()?.into(),
        top: 20,
        json: false,
    };
    while let Some(arg) = args.next() {
        match arg.to_str()? {
            "--json" => opcoes.json = true,
            "--top" => opcoes.top = args.next()?.to_str()?.parse().ok()?,
            _ => return None,
        }
    }
    Some(opcoes)
}

fn sem_acesso(arvore: &Arvore) -> Vec<Id> {
    arvore
        .ids()
        .filter(|&id| arvore.no(id).sem_acesso)
        .collect()
}

fn relatorio_json(arvore: &Arvore, top: usize, tempo: Duration) -> serde_json::Value {
    let item = |id: Id| {
        let no = arvore.no(id);
        json!({ "caminho": arvore.caminho(id).to_string_lossy(), "tamanho": no.tamanho })
    };
    let itens = |ids: Vec<Id>| ids.into_iter().map(item).collect::<Vec<_>>();
    let raiz = arvore.raiz();
    json!({
        "pasta": arvore.caminho(Arvore::RAIZ).to_string_lossy(),
        "tamanho": raiz.tamanho,
        "arquivos": raiz.arquivos,
        "pastas": raiz.pastas,
        "segundos": tempo.as_secs_f64(),
        "maioresPastas": itens(agregacao::maiores_pastas(arvore, top)),
        "maioresArquivos": itens(agregacao::maiores_arquivos(arvore, top)),
        "categorias": agregacao::por_categoria(arvore),
        "extensoes": agregacao::por_extensao(arvore),
        "idade": agregacao::por_idade(arvore, scan::segundos(SystemTime::now())),
        "lixo": lixo::detectar(arvore, scan::segundos(SystemTime::now())).iter().map(|l| json!({
            "caminho": arvore.caminho(l.id).to_string_lossy(),
            "tipo": l.explicacao.tipo,
            "tamanho": l.tamanho,
            "comoVolta": l.explicacao.como_volta,
        })).collect::<Vec<_>>(),
        "semAcesso": itens(sem_acesso(arvore)),
    })
}

fn relatorio_texto(arvore: &Arvore, top: usize, tempo: Duration) {
    let raiz = arvore.raiz();
    println!("{}", arvore.caminho(Arvore::RAIZ).display());
    println!(
        "{} ({} bytes), {} arquivos, {} pastas, em {:.2} s",
        tamanho(raiz.tamanho),
        raiz.tamanho,
        raiz.arquivos,
        raiz.pastas,
        tempo.as_secs_f64()
    );
    println!("{} pastas sem acesso", sem_acesso(arvore).len());

    println!("\nNesta pasta");
    for id in arvore
        .filhos_por_tamanho(Arvore::RAIZ)
        .into_iter()
        .take(top)
    {
        let no = arvore.no(id);
        println!("{:>10}  {}", tamanho(no.tamanho), no.nome.to_string_lossy());
    }
    println!("\nMaiores arquivos");
    for id in agregacao::maiores_arquivos(arvore, top) {
        println!(
            "{:>10}  {}",
            tamanho(arvore.no(id).tamanho),
            arvore.caminho(id).display()
        );
    }
    println!("\nPor tipo");
    imprimir_fatias(&agregacao::por_categoria(arvore));
    println!("\nPor idade");
    imprimir_fatias(&agregacao::por_idade(
        arvore,
        scan::segundos(SystemTime::now()),
    ));

    let lixos = lixo::detectar(arvore, scan::segundos(SystemTime::now()));
    println!(
        "\nDá para limpar: {} em {} itens",
        tamanho(lixo::total(&lixos)),
        lixos.len()
    );
    for l in lixos.iter().take(top) {
        println!(
            "{:>10}  {} ({})",
            tamanho(l.tamanho),
            arvore.caminho(l.id).display(),
            l.explicacao.rotulo
        );
    }
}

fn imprimir_fatias(fatias: &[agregacao::Fatia]) {
    for f in fatias {
        println!(
            "{:>10}  {} ({} arquivos)",
            tamanho(f.tamanho),
            f.nome,
            f.arquivos
        );
    }
}

/// Usa base 1024, como o Explorer do Windows.
fn tamanho(bytes: u64) -> String {
    let mut valor = bytes as f64;
    let mut unidade = "B";
    for proxima in ["KB", "MB", "GB", "TB"] {
        if valor < 1024.0 {
            break;
        }
        valor /= 1024.0;
        unidade = proxima;
    }
    format!("{valor:.1} {unidade}").replace('.', ",")
}
