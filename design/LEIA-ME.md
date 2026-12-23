# Baguncinha: pacote de design

App desktop Windows de análise e limpeza de disco. Implementação prevista: Tauri 2 + React + TypeScript.

Abra `index.html` para ver todas as telas. Tudo funciona sem internet. Os HTML são mockups: os links entre telas funcionam, mas filtros, busca e caixas são só visuais. "Baguncinha" é nome provisório e os dados do disco são fictícios.

## Telas

| HTML | Imagem (2x) | Tela |
|---|---|---|
| `telas/01-explorador.html` | `imagens/01-explorador.png` | Explorador |
| `telas/02-resumo.html` | `imagens/02-resumo.png` | Resumo |
| `telas/03-duplicados.html` | `imagens/03-duplicados.png` | Duplicados |
| `telas/04-revisao-limpeza.html` | `imagens/04-revisao-limpeza.png` | Revisão de limpeza |
| `telas/05-limpeza-concluida.html` | `imagens/05-limpeza-concluida.png` | Limpeza concluída |
| `telas/06-explorador-estreito.html` | `imagens/06-explorador-estreito.png` | Explorador em 900 × 650 |
| `telas/07-explorador-claro.html` | `imagens/07-explorador-claro.png` | Explorador no tema claro |
| `telas/08-estados.html` | `imagens/08-estados.png` | Estados e microinterações |
| `telas/09-ficha.html` | `imagens/09-ficha.png` | Ficha de design |

## Estrutura da janela (1280 × 800)

- Barra de título própria: 40 px.
- Barra lateral: 216 px. Quatro destinos (Explorador, Resumo, Duplicados, Limpeza) e os discos embaixo.
- Área central: ocupa o resto. Caminho, título, lista e rodapé de limpeza (60 px).
- Painel de detalhes: 312 px.
- Abaixo de 1100 px de largura: a lateral vira trilho de ícones de 64 px e os detalhes descem para um cartão no rodapé (tela 06).

## Cores

| Token | Escuro | Claro | Uso |
|---|---|---|---|
| fundo | `#0A0A0C` | `#FCFCFD` | Área da lista e painel de detalhes |
| lateral | `#000000` | `#F3F2F6` | Navegação e barra de título |
| superficie | `#151518` | `#F4F3F7` | Cartões, busca, rodapé, modal |
| superficie-alta | `#232328` | `#E5E3EB` | Trilho das barras, hover, botão neutro |
| linha | `#2E2E35` | `#DDDAE5` | Divisórias e contornos |
| texto | `#F4F3F7` | `#17151C` | Título e item |
| texto-apoio | `#B8B6C2` | `#4E4A59` | Metadado |
| texto-rotulo | `#9492A0` | `#676273` | Rótulo e dica |
| roxo | `#9B6BFF` | `#6B35E0` | Ação principal, seleção, foco |
| roxo-fundo | `#261A42` | `#E9DFFF` | Fundo do item selecionado e da aba ativa |
| lilas | `#CBAAFF` | `#8A3FD1` | Tudo que é recriável ou limpável |
| roxo-profundo | `#7F55F7` | `#5B3FC9` | Pastas e mídia |
| orquidea | `#DB8CFF` | `#8E2FA8` | Código, dados, sucesso |
| quente | `#FF9466` | `#B8431A` | Só alerta e perigo |
| quente-fundo | `#3A2329` | `#FFE6DB` | Fundo de alerta |
| sobre-roxo | `#000000` | `#FFFFFF` | Texto em cima do roxo |

O treemap e a rosca do Resumo usam tons próprios, definidos direto em `telas/02-resumo.html`.

## Tipografia, espaço e raios

- Geist na interface, Geist Mono só em caminhos. Números com `font-variant-numeric: tabular-nums`.
- Destaque 36/42 600. Título 28/36 600. Seção 16/22 600. Item 14/20 500. Metadado 13/20 400. Rótulo 12/16 400.
- Espaços: 4, 8, 12, 16, 20, 28. Raios: 8 em ícones, 10 em botões e linhas, 16 em cartões, 20 no modal.

## Comportamento

- **Linha da lista:** 44 px de altura fixa. Hover clareia o fundo em 120 ms. Clique seleciona, a caixa marca para limpeza, duplo clique abre a pasta.
- **Barra de proporção:** porcentagem em relação à pasta pai.
- **Scan em andamento:** progresso no cartão do disco. As linhas entram e se reordenam em lotes a cada 500 ms, sem travar a navegação. Tem Pausar.
- **Pasta com 286 mil arquivos:** só as linhas visíveis existem na tela. A rolagem mostra o tamanho em que você está.
- **Nome longo:** corte no meio, preservando o início e a extensão. O caminho completo fica nos detalhes, com Copiar.
- **Item protegido:** cadeado, cinza e caixa bloqueada, com o motivo.
- **Pasta vazia e permissão negada:** ver a tela 08.
- **Duplicados:** uma cópia de cada grupo sempre fica. A sugestão é manter a mais antiga.

## Regras da limpeza

1. Nada é apagado direto. Tudo passa pela revisão (tela 04) e vai para a Lixeira do Windows.
2. Mover para a Lixeira não libera espaço na hora. A tela mostra o espaço livre depois de esvaziar a Lixeira.
3. Item maior que o limite da Lixeira seria apagado de vez pelo Windows. A revisão deve separar esse item em cor quente e pedir confirmação só para ele. **Esta variação ainda não foi desenhada.**
4. Desfazer restaura os itens e vale até a Lixeira ser esvaziada.
5. O botão de confirmar é roxo, porque a ação pode ser desfeita. A cor quente fica só para alerta e perigo.

## Atalhos

| Ação | Tecla |
|---|---|
| Buscar | Ctrl F |
| Selecionar tudo | Ctrl A |
| Marcar item | Espaço |
| Abrir pasta | Enter |
| Voltar uma pasta | Backspace |
| Revisar limpeza | Del |
| Confirmar na revisão | Ctrl Enter |
| Cancelar | Esc |
| Desfazer | Ctrl Z |
| Escanear de novo | F5 |

## Como usar no projeto

- Importe `fontes/fontes.css` e `tokens/tokens.css`. O tema claro liga com `data-tema="claro"` no `<html>`.
- Os mockups usam nomes curtos de variáveis (`--bg`, `--ac`). No app, use os nomes de `tokens.css`.
- Os SVG de `icones/` usam `currentColor`: a cor vem do texto quando o SVG está embutido na página, não em `<img>`.
- As fontes Geist e Geist Mono têm licença própria, incluída em `fontes/`.
