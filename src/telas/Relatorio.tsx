import { useEffect, useState, type ReactNode } from 'react'
import {
  api,
  type Disco,
  type Exemplo,
  type GrupoDoRelatorio,
  type Instalado,
  type Relatorio as Dados,
} from '../api'
import type { Sessao } from '../App'
import { Tecla } from '../componentes'
import { contar, haQuanto, mesEAno, porcento, tamanho } from '../formato'
import { Icone, Selo } from '../Icone'

const DIA = 24 * 60 * 60
/** Sem abrir por mais tempo que isso, vale perguntar se a pessoa ainda joga. */
const PARADO = 60 * DIA

const GRUPOS: Record<GrupoDoRelatorio, [nome: string, cor: string]> = {
  jogos: ['Jogos', '#7F55F7'],
  programas: ['Programas', '#9B6BFF'],
  windows: ['Windows', '#6B6875'],
  projetos: ['Projetos com Git', '#CBAAFF'],
  recriavel: ['Recriável', '#DB8CFF'],
  discosVirtuais: ['Discos virtuais', '#5A2FB8'],
  midia: ['Fotos e vídeos', '#B14FC5'],
  documentos: ['Documentos e compactados', '#F0E6FF'],
  lixeira: ['Lixeira', '#8A8794'],
  outros: ['Outros', '#45434E'],
}

const parado = (jogo: Instalado, agora: number) =>
  jogo.nuncaAberto || (jogo.ultimoUso !== null && agora - jogo.ultimoUso > PARADO)
const semData = (jogo: Instalado) => !jogo.nuncaAberto && jogo.ultimoUso === null
const somar = (itens: { tamanho: number }[]) => itens.reduce((soma, item) => soma + item.tamanho, 0)

function quandoUsou(programa: Instalado): string {
  if (programa.nuncaAberto) return 'A Steam não tem registro de você ter aberto'
  if (programa.ultimoUso !== null) return `Aberto pela última vez em ${mesEAno(programa.ultimoUso)}`
  return programa.chave ? '' : 'Não está na lista de programas do Windows'
}

export function Relatorio(props: {
  sessao: Sessao
  terminou: boolean
  mudancas: number
  disco?: Disco
  desperdicio: number | null
  aoAbrir: (pasta: number, item?: number | null) => void
  aoRevisarItens: (ids: number[]) => void
  aoVerDuplicados: () => void
  aoEscanearDeNovo: () => void
  aoFalhar: (erro: unknown) => void
}) {
  const { sessao, terminou, mudancas, aoFalhar } = props
  const [dados, setDados] = useState<Dados | null>(null)
  const [copiou, setCopiou] = useState(false)

  useEffect(() => {
    if (!terminou) return
    let vale = true
    api.relatorio().then((novos) => vale && setDados(novos), aoFalhar)
    return () => {
      vale = false
    }
  }, [terminou, mudancas, aoFalhar])

  const nome = sessao.raiz.split('\\').pop() ?? sessao.raiz
  if (!terminou || !dados)
    return (
      <main className="central estado-central">
        <h1>{terminou ? 'Montando o relatório…' : 'O relatório sai no fim do scan'}</h1>
        <p>Enquanto isso, dá para navegar pelo que já foi lido no Explorador.</p>
      </main>
    )

  const agora = Date.now() / 1000
  const parados = dados.jogos.filter((jogo) => parado(jogo, agora))
  const incertos = dados.jogos.filter(semData)
  const emUso = dados.jogos.filter((jogo) => !parado(jogo, agora) && !semData(jogo))
  const inteiro = sessao.raiz.length === 2 && props.disco
  const maior = dados.partes[0]

  const seguro = dados.recriavel.tamanho + dados.instaladores.tamanho
  const decidir =
    somar(parados) + dados.instaladoresDeJogos.tamanho + dados.downloadsParados.tamanho
  const lista = new Intl.ListFormat('pt-BR')
  const comPoucoRisco = [
    dados.instaladores.tamanho > 0 && 'instaladores antigos',
    dados.recriavel.tamanho > 0 && 'coisas recriáveis',
  ].filter((nome) => nome !== false)
  const aDecidir = [
    parados.length > 0 && 'jogos sem uso recente',
    dados.instaladoresDeJogos.tamanho > 0 && 'instaladores de jogos',
    dados.downloadsParados.tamanho > 0 && 'downloads esquecidos',
  ].filter((nome) => nome !== false)
  const maiorItem = dados.exemplos.maiores[0]
  const frases = [
    inteiro &&
      `O disco ${nome} tem ${tamanho(inteiro.livre, 0)} livres de ${tamanho(inteiro.total, 0)}`,
    !inteiro &&
      maiorItem &&
      `A pasta tem ${tamanho(dados.tamanho)}. O maior item é "${maiorItem.nome}", com ${tamanho(maiorItem.tamanho)}`,
    inteiro &&
      maior &&
      `O que mais ocupa é "${GRUPOS[maior.grupo][0]}", com ${tamanho(maior.tamanho)}, ${porcento(maior.tamanho / dados.tamanho)} do que foi escaneado`,
    seguro > 0 && `Dá para liberar ${tamanho(seguro)} com pouco risco: ${lista.format(comPoucoRisco)}`,
    decidir > 0 &&
      `${seguro > 0 ? 'Mais' : 'Outros'} ${tamanho(decidir)} dependem de você: ${lista.format(aDecidir)}`,
  ].filter((frase): frase is string => !!frase)

  const verItem = (item: Exemplo) => props.aoAbrir(item.pai, item.id)
  const desinstalar = (chave: string) => void api.desinstalar(chave).catch(aoFalhar)

  const programas = (lista: Instalado[]) => (
    <ul className="achado-lista">
      {lista.map((programa) => (
        <li key={programa.id}>
          <span>
            <span className="cortar forte">{programa.nome}</span>
            <span className="cortar rotulo">{quandoUsou(programa)}</span>
          </span>
          <strong>{tamanho(programa.tamanho)}</strong>
          <button className="botao-texto" onClick={() => props.aoAbrir(programa.id)}>
            Ver pasta
          </button>
          {programa.chave ? (
            <button className="botao medio" onClick={() => desinstalar(programa.chave!)}>
              Desinstalar…
            </button>
          ) : (
            <button className="botao medio" onClick={() => props.aoRevisarItens([programa.id])}>
              Revisar
            </button>
          )}
        </li>
      ))}
    </ul>
  )
  const arquivos = (lista: Exemplo[], total: number) => (
    <ul className="achado-lista">
      {lista.map((item) => (
        <li key={item.id}>
          <Selo item={item} />
          <span>
            <span className="cortar forte">{item.nome}</span>
            <span className="cortar rotulo" title={item.pasta}>
              {haQuanto(item.modificado)}, em {item.pasta}
            </span>
          </span>
          <strong>{tamanho(item.tamanho)}</strong>
          <button className="botao-texto" onClick={() => verItem(item)}>
            Ver
          </button>
        </li>
      ))}
      {total > lista.length && (
        <li className="rotulo">e mais {contar(total - lista.length, 'item menor', 'itens menores')}</li>
      )}
    </ul>
  )
  const revisar = (ids: number[]) => (
    <button className="botao" onClick={() => props.aoRevisarItens(ids)}>
      Revisar
    </button>
  )

  const achados: Achado[] = [
    {
      mostrar: !inteiro && dados.maiores.ids.length > 0,
      icone: 'explorador',
      titulo: 'O que mais pesa aqui',
      tamanho: null,
      texto: 'Os maiores itens desta pasta, usados ou não.',
      corpo: arquivos(dados.exemplos.maiores, dados.maiores.ids.length),
    },
    {
      mostrar: parados.length > 0,
      icone: 'aplicativo',
      titulo: parados.length === 1 ? 'Você ainda joga este?' : 'Você ainda joga estes?',
      tamanho: somar(parados),
      texto: `${contar(parados.length, 'jogo', 'jogos')} da Steam sem uso há mais de 2 meses. Se não joga mais, desinstale: dá para baixar de novo depois.`,
      corpo: programas(parados),
    },
    {
      mostrar: incertos.length > 0,
      icone: 'aplicativo',
      titulo: 'E destes jogos, usa algum?',
      tamanho: somar(incertos),
      texto: 'Só a Steam informa a última vez que um jogo foi aberto. Estes vieram de outro lugar.',
      corpo: programas(incertos),
    },
    {
      mostrar: dados.instaladoresDeJogos.ids.length > 0,
      icone: 'compactado',
      titulo: 'Instaladores de jogos guardados',
      tamanho: dados.instaladoresDeJogos.tamanho,
      texto: 'Se o jogo já está instalado, ele não precisa mais destes arquivos.',
      corpo: arquivos(dados.exemplos.instaladoresDeJogos, dados.instaladoresDeJogos.ids.length),
      acao: revisar(dados.instaladoresDeJogos.ids),
    },
    {
      mostrar: dados.instaladores.ids.length > 0,
      icone: 'compactado',
      titulo: `${contar(dados.instaladores.ids.length, 'instalador parado', 'instaladores parados')} em Downloads`,
      tamanho: dados.instaladores.tamanho,
      texto: 'Estão lá há mais de 30 dias. Com o programa instalado, não fazem falta. Confira só se algum não roda direto, sem instalar.',
      corpo: arquivos(dados.exemplos.instaladores, dados.instaladores.ids.length),
      acao: revisar(dados.instaladores.ids),
    },
    {
      mostrar: dados.downloadsParados.ids.length > 0,
      icone: 'pasta',
      titulo: 'Downloads esquecidos',
      tamanho: dados.downloadsParados.tamanho,
      texto: `${contar(dados.downloadsParados.ids.length, 'item sem mudança', 'itens sem mudança')} há mais de 6 meses. Confira antes: pode haver algo que você queira guardar.`,
      corpo: arquivos(dados.exemplos.downloadsParados, dados.downloadsParados.ids.length),
      acao: revisar(dados.downloadsParados.ids),
    },
    {
      mostrar: dados.recriavel.ids.length > 0,
      icone: 'dependencias',
      titulo: 'Coisas que os programas recriam',
      tamanho: dados.recriavel.tamanho,
      texto: 'Dependências, caches, compilações e temporários. Voltam quando você precisar deles.',
      corpo: arquivos(dados.exemplos.recriavel, dados.recriavel.ids.length),
      acao: revisar(dados.recriavel.ids),
    },
    {
      mostrar: dados.esquecidos.ids.length > 0,
      icone: 'temporarios',
      titulo: 'Arquivos grandes sem mudança há mais de 1 ano',
      tamanho: dados.esquecidos.tamanho,
      texto: 'Se quiser guardar, uma opção é passar para outro disco.',
      corpo: arquivos(dados.exemplos.esquecidos, dados.esquecidos.ids.length),
    },
    {
      mostrar: dados.naLixeira > 0,
      icone: 'lixeira',
      titulo: 'A Lixeira ainda ocupa espaço',
      tamanho: dados.naLixeira,
      texto: 'O espaço só volta depois de esvaziar. Aí não dá mais para restaurar.',
      acao: (
        <button className="botao" onClick={() => void api.abrirLixeira().catch(aoFalhar)}>
          Abrir a Lixeira
        </button>
      ),
    },
    {
      mostrar: true,
      icone: 'duplicados',
      titulo: 'Arquivos repetidos',
      tamanho: props.desperdicio,
      texto:
        props.desperdicio === null
          ? 'Esta busca é à parte, porque precisa ler o conteúdo dos arquivos.'
          : 'É o que as cópias a mais ocupam.',
      acao: (
        <button className="botao" onClick={props.aoVerDuplicados}>
          {props.desperdicio === null ? 'Procurar' : 'Ver duplicados'}
        </button>
      ),
    },
    {
      mostrar: dados.programas.length > 0,
      icone: 'codigo',
      titulo: 'Programas que mais ocupam',
      tamanho: null,
      texto: 'O Windows não informa quando foram usados. Veja se algum já não serve.',
      corpo: programas(dados.programas),
    },
    {
      mostrar: dados.discosVirtuais.ids.length > 0,
      icone: 'dados',
      titulo: 'Discos virtuais',
      tamanho: dados.discosVirtuais.tamanho,
      texto:
        'São do WSL, do Docker ou de máquinas virtuais. Não apague o arquivo: tudo que há dentro vai junto. Limpe por dentro do programa que o criou.',
      corpo: arquivos(dados.exemplos.discosVirtuais, dados.discosVirtuais.ids.length),
    },
    {
      mostrar: dados.hibernacao > 0,
      icone: 'disco',
      titulo: 'Hibernação do Windows',
      tamanho: dados.hibernacao,
      texto:
        'Se você nunca hiberna o PC, o comando powercfg /h off, num terminal de administrador, libera este espaço. Ele também desliga a inicialização rápida.',
    },
  ]
  const visiveis = achados.filter((achado) => achado.mostrar)

  const copiar = () => {
    const linhas = [
      `Relatório de ${sessao.raiz}, ${new Date().toLocaleDateString('pt-BR')}`,
      '',
      ...frases.map((frase) => `${frase}.`),
      '',
      'Para onde vai o espaço',
      ...dados.partes.map((parte) => `- ${GRUPOS[parte.grupo][0]}: ${tamanho(parte.tamanho)}`),
      ...visiveis.flatMap((achado) => [
        '',
        achado.titulo + (achado.tamanho ? ` (${tamanho(achado.tamanho)})` : ''),
        achado.texto,
      ]),
      '',
      ...(dados.jogos.length ? ['Jogos'] : []),
      ...dados.jogos.map((jogo) =>
        [`- ${jogo.nome}: ${tamanho(jogo.tamanho)}`, quandoUsou(jogo)].filter(Boolean).join('. '),
      ),
    ]
    void navigator.clipboard.writeText(linhas.join('\n')).then(() => {
      setCopiou(true)
      setTimeout(() => setCopiou(false), 2000)
    }, aoFalhar)
  }

  return (
    <main className="central pagina">
      <header>
        <h1>Relatório de {nome}</h1>
        <div className="acoes fim">
          <button className="botao contorno" onClick={copiar}>
            <Icone nome={copiou ? 'ok' : 'copiar'} />
            {copiou ? 'Copiado' : 'Copiar'}
          </button>
          <button className="botao" onClick={props.aoEscanearDeNovo}>
            <Icone nome="escanear" />
            Escanear de novo<Tecla>F5</Tecla>
          </button>
        </div>
      </header>

      <section className="cartao relatorio-topo">
        <p>{frases.map((frase) => `${frase}.`).join(' ')}</p>
        <div className="relatorio-barra" aria-hidden="true">
          {dados.partes.map((parte) => (
            <span
              key={parte.grupo}
              style={{ flexGrow: parte.tamanho, background: GRUPOS[parte.grupo][1] }}
            />
          ))}
        </div>
        <ul className="relatorio-legenda">
          {dados.partes.map((parte) => (
            <li key={parte.grupo}>
              <i style={{ background: GRUPOS[parte.grupo][1] }} />
              <span>{GRUPOS[parte.grupo][0]}</span>
              <strong>{tamanho(parte.tamanho)}</strong>
            </li>
          ))}
        </ul>
      </section>

      {visiveis.map((achado) => (
        <section key={achado.titulo} className="cartao achado">
          <div className="achado-topo">
            <span className="selo" style={{ width: 40, height: 40, color: 'var(--cor-lilas)' }}>
              <Icone nome={achado.icone} tamanho={22} />
            </span>
            <div>
              <h2>{achado.titulo}</h2>
              <p className="apoio">{achado.texto}</p>
            </div>
            {!!achado.tamanho && (
              <span className="titulo-tamanho">{tamanho(achado.tamanho)}</span>
            )}
            {achado.acao}
          </div>
          {achado.corpo}
        </section>
      ))}

      {emUso.length > 0 && (
        <p className="rotulo relatorio-fim">
          Você abriu nos últimos 2 meses, então ficaram de fora:{' '}
          {emUso.map((jogo) => `${jogo.nome} (${tamanho(jogo.tamanho)})`).join(', ')}.
        </p>
      )}
    </main>
  )
}

interface Achado {
  mostrar: boolean
  icone: string
  titulo: string
  tamanho: number | null
  texto: string
  corpo?: ReactNode
  acao?: ReactNode
}
