# Bancada

App desktop para Windows que mostra onde o espaço do disco está e ajuda a limpar com segurança. Feito com Tauri 2, React e Rust. "Bancada" é um nome provisório.

## Instalar

1. Gere o instalador (veja abaixo) ou baixe `Bancada_0.2.1_x64-setup.exe`.
2. Abra o arquivo. A instalação é só para o seu usuário e não pede administrador.
3. O app ainda não tem assinatura digital, então o SmartScreen pode mostrar "O Windows protegeu o computador". Clique em **Mais informações** e depois em **Executar assim mesmo**. Faça isso só com um instalador que você gerou ou que veio de quem você confia.

O app usa o WebView2, que já vem no Windows 11. Se faltar, o instalador baixa.

## Usar

- **Explorador:** pastas e arquivos do maior para o menor. Dá para navegar durante o scan.
- **Relatório:** abre no fim do scan de um disco ou de uma pasta. Diz para onde vai o espaço e o que vale a pena olhar: jogos sem uso, instaladores e downloads parados, coisas recriáveis e programas grandes. Tudo é calculado no seu computador, e quem desinstala é a Steam ou o Windows.
- **Resumo:** mapa das maiores pastas, tipos de arquivo e o que dá para recriar (node_modules, caches, saída de compilação).
- **Duplicados:** compara o conteúdo de arquivos de 1 MB ou mais e sugere manter a cópia mais antiga.
- **Limpeza:** revisão do que foi marcado, antes de ir para a Lixeira.

| Tecla | Ação |
| --- | --- |
| Setas, Page Up/Down, Home, End | Andar na lista |
| → e ← | Expandir e recolher a pasta |
| Enter, Backspace | Entrar na pasta, voltar (na raiz, vai para os discos) |
| Espaço, Ctrl+clique | Marcar o item |
| Shift+clique, Ctrl+A | Marcar um intervalo, marcar tudo |
| Ctrl+F | Buscar |
| Del, depois Ctrl+Enter | Revisar, mover para a Lixeira |
| Ctrl+Z | Desfazer a última limpeza |
| F5 | Escanear de novo |

A busca aceita nome e filtros juntos: `size>1gb`, `ext:mp4`, `age>6mo`.

## Segurança

- Nada é apagado de vez. Tudo vai para a Lixeira; o que não cabe nela é recusado.
- Desfazer vale para a última limpeza, com o app aberto e antes de esvaziar a Lixeira. Depois disso, restaure pela própria Lixeira.
- O que o Windows usa para funcionar fica bloqueado. Outros itens protegidos, como programas instalados, só entram na limpeza se você digitar o nome deles.
- A revisão avisa quando um item tem arquivos salvos no Git.
- Os caminhos são conferidos no Rust na hora de limpar, e não só na interface.

## Desenvolver

Você precisa do Node 20 ou mais novo, do [Rust](https://rustup.rs) e, no Visual Studio, do compilador C++ (MSVC) e do Windows SDK.

```powershell
npm install
npm run tauri dev      # app com recarga automática
npm run tauri build    # gera o instalador em target\release\bundle\nsis
npm test
npm run build          # o cargo precisa da pasta dist
cargo test --workspace
```

O motor também roda pelo terminal:

```powershell
cargo run --release -p bancada-cli -- scan C:\Repos --top 20
cargo run --release -p bancada-cli -- scan C:\Repos --json > relatorio.json
```

A versão fica em `package.json` e em `Cargo.toml`. Mude nos dois.

## Estrutura

- `crates/motor`: scan, busca, relatório, duplicados, proteção e Lixeira. Não conhece a interface.
- `crates/cli`: relatório no terminal.
- `src-tauri`: comandos que ligam o motor à interface.
- `src`: interface em React. As telas ficam em `src/telas`.
- `design`: mockups, cores, fontes e regras da interface.

## Como os números são contados

- **Tamanho:** é o tamanho do arquivo, como o campo "Tamanho" do Explorer, e não o "Tamanho em disco".
- **Junctions e links simbólicos:** aparecem na lista, mas não são percorridos e valem 0 bytes.
- **Hardlinks:** cada nome conta o tamanho inteiro, como no Explorer. Pastas que usam muitos hardlinks, como as do pnpm, podem liberar menos espaço do que mostram.
- **Pastas sem permissão:** são marcadas, e o total delas pode estar menor que o real.
- **Data de uma pasta:** é a do arquivo mais recente dentro dela.

## Licença

MIT. As fontes Geist, em `design/fontes`, têm licença própria.
