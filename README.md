<div align="center">

<img src="design/icone.svg" width="88" alt="">

# Baguncinha

**Descubra o que está enchendo o seu disco e limpe sem medo de errar.**

Aplicativo gratuito para Windows, em português.

### [⬇️ Baixar o Baguncinha](https://github.com/juliangcaires/baguncinha/releases/latest)

Windows 10 ou 11, 64 bits. Testado no Windows 11.

<img src="docs/imagens/relatorio.png" width="860" alt="Relatório do disco C: com os jogos parados e o espaço que cada tipo de arquivo ocupa">

<sub>As imagens usam dados de exemplo.</sub>

</div>

## O que ele faz

- **Relatório:** diz para onde foi o espaço e o que vale a pena olhar, como jogos que você não abre há meses, instaladores esquecidos em Downloads e arquivos que os programas recriam.
- **Explorador:** mostra pastas e arquivos do maior para o menor.
- **Duplicados:** acha arquivos repetidos comparando o conteúdo, e não só o nome.
- **Limpeza:** manda para a Lixeira só o que você marcou e revisou, com botão de desfazer.

## Como instalar

1. Abra a [página de download](https://github.com/juliangcaires/baguncinha/releases/latest) e, em **Assets**, clique no arquivo que termina em `-setup.exe`.
2. Abra o arquivo baixado.
3. O Windows deve mostrar a tela azul **"O Windows protegeu o computador"**. Clique em **Mais informações** e depois em **Executar assim mesmo**.
4. Siga o instalador. Ele não pede senha de administrador.

> **Por que aparece esse aviso?** O Windows desconfia de programas sem assinatura digital, que é paga, e o Baguncinha ainda não tem uma. Baixe sempre por esta página. O código está todo aqui para quem quiser conferir.

Para atualizar, baixe a versão nova e instale por cima. Para remover, use **Configurações > Aplicativos** no Windows.

## Como usar

1. Escolha um disco ou uma pasta. Um disco cheio leva cerca de 1 minuto.
2. Leia o **Relatório**, que abre sozinho no fim.
3. Clique em **Revisar** no que quiser limpar, ou marque itens no **Explorador**.
4. Confira a lista e clique em **Mover para a Lixeira**.
5. Se mudou de ideia, clique em **Desfazer**.

O espaço só volta de verdade depois que você esvazia a Lixeira.

| No Explorador | Na revisão |
| --- | --- |
| <img src="docs/imagens/explorador.png" alt="Lista de pastas da maior para a menor, com os detalhes do item ao lado"> | <img src="docs/imagens/limpeza.png" alt="Revisão com os itens que vão para a Lixeira e o espaço que será liberado"> |

## Perguntas comuns

**Ele pode apagar algo importante?**
Ele não apaga nada sozinho nem de vez: tudo passa pela sua revisão e vai para a Lixeira. Mesmo assim, confira a lista antes de confirmar. O que o Windows usa para funcionar fica bloqueado.

**Até quando dá para desfazer?**
Com o app aberto e antes de esvaziar a Lixeira, dá para desfazer a última limpeza. Depois de fechar o app, restaure pela própria Lixeira.

**Meus dados vão para algum lugar?**
Não. O app não tem conta nem coleta de dados, e a análise é toda feita no seu computador.

**Por que ele recusou um item?**
Provavelmente o item é maior que o limite da sua Lixeira. O Windows apagaria de vez, então o Baguncinha não deixa.

**Ele desinstala meus jogos?**
Não. O botão abre a Steam ou a tela de aplicativos do Windows, e é você quem confirma por lá.

**Achei um problema. E agora?**
Conte em [Issues](https://github.com/juliangcaires/baguncinha/issues) o que você fez e o que apareceu. Se mandar um print, veja antes se ele não mostra algo pessoal.

<details>
<summary><strong>Atalhos e filtros de busca</strong></summary>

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

</details>

<details>
<summary><strong>Como os números são contados</strong></summary>

- **Tamanho:** é o do arquivo, como o campo "Tamanho" do Explorer, e não o "Tamanho em disco".
- **Junctions e links simbólicos:** aparecem na lista, mas não são percorridos e valem 0 bytes.
- **Hardlinks:** cada nome conta o tamanho inteiro, como no Explorer. Pastas com muitos hardlinks, como as do pnpm, podem liberar menos espaço do que mostram.
- **Pastas sem permissão:** são marcadas, e o total delas pode estar menor que o real.
- **Data de uma pasta:** é a do arquivo mais recente dentro dela.

</details>

## Para quem programa

Feito com [Tauri 2](https://tauri.app), React e Rust. Você precisa do Node 20 ou mais novo, do [Rust](https://rustup.rs) e, no Visual Studio, do compilador C++ (MSVC) e do Windows SDK.

```powershell
npm install
npm run tauri dev      # app com recarga automática
npm run tauri build    # instalador em target\release\bundle\nsis
npm test
npm run build          # o cargo precisa da pasta dist
cargo test --workspace
```

O motor também roda pelo terminal:

```powershell
cargo run --release -p baguncinha-cli -- scan C:\Repos --top 20
```

| Pasta | O que tem |
| --- | --- |
| `crates/motor` | Scan, busca, relatório, duplicados, proteção e Lixeira. Não conhece a interface |
| `crates/cli` | Relatório no terminal |
| `src-tauri` | Comandos que ligam o motor à interface |
| `src` | Interface em React. As telas ficam em `src/telas` |
| `design` | Mockups, cores, fontes e regras da interface |

**Publicar uma versão:** mude o número em `package.json` e em `Cargo.toml`, faça o commit e envie uma tag igual, como `v0.3.0`. O GitHub gera o instalador e cria a página de download.

## Licença

[MIT](LICENSE). As fontes Geist, em `design/fontes`, têm licença própria.
