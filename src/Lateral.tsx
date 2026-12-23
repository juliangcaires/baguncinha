import type { ReactNode } from 'react'
import { api, type Disco, type Progresso } from './api'
import type { Sessao, Tela } from './App'
import { Barra, useEstreito } from './componentes'
import { duracao, numero, tamanho } from './formato'
import { Icone } from './Icone'

const SVG: Record<Tela | 'limpeza', ReactNode> = {
  explorador: <path d="M2 4h5M2 9h9M2 14h14" />,
  relatorio: (
    <>
      <rect x="3" y="2" width="12" height="14" rx="2" />
      <path d="M6 6h6M6 9h6M6 12h3" />
    </>
  ),
  resumo: (
    <>
      <rect x="2" y="2" width="8" height="14" rx="2" />
      <path d="M13 3.5h2.5M13 9h2.5M13 14.5h2.5" />
    </>
  ),
  duplicados: (
    <>
      <rect x="2" y="2" width="10" height="10" rx="2.5" />
      <path d="M15.5 6.5v7a2.5 2.5 0 0 1-2.5 2.5h-7" />
    </>
  ),
  limpeza: (
    <path d="M2.5 4.5h13M7 2h4M4 4.5l.8 10a1.5 1.5 0 0 0 1.5 1.5h5.4a1.5 1.5 0 0 0 1.5-1.5l.8-10" />
  ),
}

const TELAS: [Tela, string][] = [
  ['explorador', 'Explorador'],
  ['relatorio', 'Relatório'],
  ['resumo', 'Resumo'],
  ['duplicados', 'Duplicados'],
]

const letra = (raiz: string) => raiz.slice(0, 2)

export function Lateral(props: {
  /** `null` na tela inicial. */
  tela: Tela | null
  relatorioNovo: boolean
  discos: Disco[]
  sessao: Sessao | null
  progresso: Progresso | null
  itensNaLimpeza: number
  desperdicio: number | null
  aoTrocarTela: (tela: Tela) => void
  aoAbrirLimpeza: () => void
  aoEscanear: (caminho: string) => void
  aoEscolherPasta: () => void
  aoFalhar: (erro: unknown) => void
}) {
  const estreito = useEstreito()
  const { sessao, progresso, itensNaLimpeza } = props
  const escaneando = progresso?.situacao === 'escaneando' || progresso?.situacao === 'pausado'

  const link = (chave: Tela | 'limpeza', rotulo: string, extra?: ReactNode) => (
    <button
      key={chave}
      className="nav-item"
      aria-current={props.tela === chave ? 'page' : undefined}
      title={estreito ? rotulo : undefined}
      onClick={() => (chave === 'limpeza' ? props.aoAbrirLimpeza() : props.aoTrocarTela(chave))}
    >
      <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor">
        {SVG[chave]}
      </svg>
      <span className="nav-rotulo">{rotulo}</span>
      {extra}
    </button>
  )

  return (
    <nav className="lateral" aria-label="Principal">
      {TELAS.map(([chave, rotulo]) =>
        link(
          chave,
          rotulo,
          chave === 'duplicados' && props.desperdicio ? (
            <span className="nav-valor">{tamanho(props.desperdicio)}</span>
          ) : (
            chave === 'relatorio' &&
            props.relatorioNovo && <span className="nav-contador">Novo</span>
          ),
        ),
      )}
      {link(
        'limpeza',
        'Limpeza',
        itensNaLimpeza > 0 && <span className="nav-contador">{numero(itensNaLimpeza)}</span>,
      )}
      <div className="espaco" />
      <div className="discos-titulo">
        <span>Discos</span>
        <button onClick={props.aoEscolherPasta}>Abrir pasta…</button>
      </div>
      <button
        className="nav-item so-estreito"
        title="Abrir pasta…"
        aria-label="Abrir pasta…"
        onClick={props.aoEscolherPasta}
      >
        <Icone nome="pasta" tamanho={18} />
      </button>
      <div className="discos">
        {props.discos.map((disco) => {
          const atual = !!sessao && letra(sessao.raiz) === letra(disco.raiz)
          if (atual && escaneando && !estreito)
            return (
              <CartaoDeScan
                key={disco.raiz}
                disco={disco}
                sessao={sessao}
                progresso={progresso}
                aoFalhar={props.aoFalhar}
              />
            )
          const usado = (disco.total - disco.livre) / disco.total
          const texto = `${Math.round(usado * 100)}%`
          const rotulo = `${disco.nome} (${letra(disco.raiz)})`
          return (
            <button
              key={disco.raiz}
              className="disco"
              data-atual={atual}
              title={`Escanear ${rotulo}, ${texto} usado`}
              onClick={() => props.aoEscanear(disco.raiz)}
            >
              <span className="disco-curto">
                {letra(disco.raiz)} {texto}
              </span>
              <span className="disco-nome">
                {rotulo}
                <span>{texto}</span>
              </span>
              <Barra parte={usado} cor={atual ? 'var(--cor-roxo)' : 'var(--cor-texto-rotulo)'} />
              {atual && (
                <span className="disco-livre">
                  {tamanho(disco.livre, 0)} livres de {tamanho(disco.total, 0)}
                </span>
              )}
            </button>
          )
        })}
      </div>
    </nav>
  )
}

/** Quanto falta só dá para saber num disco inteiro, comparando com o espaço usado. */
export function andamento(sessao: Sessao, progresso: Progresso, disco?: Disco) {
  const inteiro = sessao.raiz.length === 2 && disco
  if (!inteiro) return { parte: null, falta: '' }
  const parte = Math.min(0.99, progresso.tamanho / (disco.total - disco.livre))
  const passou = (Date.now() - sessao.inicio) / 1000
  const falta = parte > 0.05 ? (passou / parte) * (1 - parte) : null
  return { parte, falta: falta === null ? '' : `, faltam uns ${duracao(Math.max(1, falta))}` }
}

function CartaoDeScan(props: {
  disco: Disco
  sessao: Sessao
  progresso: Progresso
  aoFalhar: (erro: unknown) => void
}) {
  const { sessao, progresso } = props
  const pausado = progresso.situacao === 'pausado'
  const { parte, falta } = andamento(sessao, progresso, props.disco)
  return (
    <div className="disco cartao-scan" data-atual="true" data-pausado={pausado}>
      <span className="disco-nome">
        <span className="cortar">
          {pausado ? 'Pausado' : 'Escaneando'} {sessao.raiz.split('\\').pop()}
        </span>
        {parte !== null && <span>{Math.floor(parte * 100)}%</span>}
      </span>
      {parte === null ? <span className="barra sem-fim" /> : <Barra parte={parte} />}
      <code className="fim-visivel" title={progresso.pastaAtual}>
        <bdi>{progresso.pastaAtual}</bdi>
      </code>
      <span className="disco-livre">
        {numero(progresso.arquivos)} arquivos{pausado ? '' : falta}
      </span>
      <span className="cartao-acoes">
        <button
          className="botao pequeno"
          onClick={() => void api.pausarScan(!pausado).catch(props.aoFalhar)}
        >
          {pausado ? 'Continuar' : 'Pausar'}
        </button>
        <button
          className="botao pequeno discreto"
          onClick={() => void api.cancelarScan().catch(props.aoFalhar)}
        >
          Parar
        </button>
      </span>
    </div>
  )
}
