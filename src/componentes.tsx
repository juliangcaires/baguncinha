import {
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
  type RefObject,
} from 'react'
import { tamanho, partirNome } from './formato'
import type { DiscoNaRevisao } from './api'

const estreita = matchMedia('(max-width: 1099px)')

/** Abaixo de 1100 px a lateral vira trilho e os detalhes descem, como na tela 06. */
export const useEstreito = () =>
  useSyncExternalStore(
    (avisar) => {
      estreita.addEventListener('change', avisar)
      return () => estreita.removeEventListener('change', avisar)
    },
    () => estreita.matches,
  )

export function Barra({ parte, cor, altura = 6 }: { parte: number; cor?: string; altura?: number }) {
  const largura = `${Math.min(100, Math.max(0, parte * 100))}%`
  return (
    <span className="barra" style={{ height: altura }}>
      <span style={{ width: largura, background: cor, minWidth: parte > 0 ? 4 : 0 }} />
    </span>
  )
}

export function Nome({ children }: { children: string }) {
  const [inicio, fim] = partirNome(children)
  return (
    <span className="nome" title={children}>
      <span className="nome-inicio">{inicio}</span>
      {fim && <span>{fim}</span>}
    </span>
  )
}

export const Tecla = ({ children }: { children: ReactNode }) => (
  <kbd className="tecla">{children}</kbd>
)

/** Caixa de diálogo nativa: prende o foco e fecha com Esc sem código extra. */
export function Modal(props: {
  titulo: string
  largura: number
  aoFechar: () => void
  children: ReactNode
}) {
  const caixa = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const dialogo = caixa.current!
    dialogo.showModal()
    return () => dialogo.close()
  }, [])
  return (
    <dialog
      ref={caixa}
      className="modal"
      aria-label={props.titulo}
      style={{ width: props.largura }}
      onCancel={(evento) => {
        evento.preventDefault()
        props.aoFechar()
      }}
    >
      {props.children}
    </dialog>
  )
}

/** Espaço livre agora e depois de esvaziar a Lixeira. */
export function EspacoLivre({
  disco,
  aMover = 0,
}: {
  disco: DiscoNaRevisao
  /** Bytes que ainda não estão na Lixeira. */
  aMover?: number
}) {
  const noPorvir = aMover + disco.lixeiraUsada
  const parte = (bytes: number) => `${(bytes / disco.total) * 100}%`
  return (
    <div className="espaco-livre">
      <div className="espaco-barra">
        <span style={{ width: parte(disco.total - disco.livre - noPorvir) }} />
        <span style={{ width: parte(noPorvir) }} />
        <span />
      </div>
      <div className="espaco-texto">
        <span>Livre agora: {tamanho(disco.livre)}</span>
        <span>
          <strong>{tamanho(disco.livre + noPorvir)} livres</strong> depois de esvaziar a Lixeira
        </span>
      </div>
    </div>
  )
}

export function useTamanhoDe(alvo: RefObject<HTMLElement | null>) {
  const [medida, setMedida] = useState({ largura: 0, altura: 0 })
  useEffect(() => {
    const observador = new ResizeObserver(([entrada]) => {
      const { width, height } = entrada!.contentRect
      setMedida({ largura: width, altura: height })
    })
    observador.observe(alvo.current!)
    return () => observador.disconnect()
  }, [alvo])
  return medida
}

/**
 * Lista virtual: só as linhas visíveis existem na página. Como a altura é fixa, a
 * posição de cada linha é uma conta simples.
 */
export function useJanela(alvo: RefObject<HTMLElement | null>, alturaLinha: number, total: number) {
  const { altura } = useTamanhoDe(alvo)
  const [topo, setTopo] = useState(0)
  const folga = 12
  const primeira = Math.min(Math.floor(topo / alturaLinha), Math.max(0, total - 1))
  const visiveis = Math.ceil(altura / alturaLinha)
  const inicio = Math.max(0, primeira - folga)
  const fim = Math.min(total, primeira + visiveis + folga)

  const mostrar = (indice: number) => {
    const caixa = alvo.current
    if (!caixa) return
    const cima = indice * alturaLinha
    const baixo = cima + alturaLinha
    // 12 é o respiro da lista em cima e embaixo.
    if (cima < caixa.scrollTop) caixa.scrollTop = cima
    else if (baixo + 12 > caixa.scrollTop + caixa.clientHeight)
      caixa.scrollTop = baixo + 12 - caixa.clientHeight
  }
  return {
    inicio,
    fim,
    primeira,
    visiveis,
    mostrar,
    aoRolar: () => setTopo(alvo.current?.scrollTop ?? 0),
  }
}
