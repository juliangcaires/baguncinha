import { useCallback, useEffect, useRef, useState } from 'react'
import {
  api,
  type Campo,
  type Consulta,
  type Disco,
  type Linha,
  type ListaAberta,
  type Progresso,
  type Total,
} from '../api'
import { Barra, Nome, Tecla, useEstreito, useJanela } from '../componentes'
import { contar, haQuanto, numero, porcento, tamanho } from '../formato'
import { Icone, Selo, aparencia } from '../Icone'
import { Detalhes } from './Detalhes'

const ALTURA = 44

/** Pasta aberta e, se veio de outra tela, o item para destacar nela. */
export interface Destino {
  pasta: number
  item: number | null
}

interface Props {
  visivel: boolean
  /** Falso com um diálogo aberto: as teclas são dele. */
  ativo: boolean
  destino: Destino
  aoIr: (destino: Destino) => void
  /** Voltar, na primeira pasta, leva à tela com os discos. */
  aoSair: () => void
  aoEscanearDeNovo: () => void
  progresso: Progresso
  fimDoScan: number
  mudancas: number
  discos: Disco[]
  total: Total
  aoMarcar: (total: Total) => void
  aoRevisar: () => void
  aoVerNoMapa: (id: number) => void
  aoBuscar: () => void
  aoFalhar: (erro: unknown) => void
}

export function Explorador(props: Props) {
  const { ativo, visivel, destino, progresso, total, aoFalhar, aoIr, aoMarcar } = props
  const estreito = useEstreito()
  const [expandidas, setExpandidas] = useState<Set<number>>(new Set())
  const [ordem, setOrdem] = useState<{ campo: Campo; crescente: boolean }>({
    campo: 'tamanho',
    crescente: false,
  })
  const [busca, setBusca] = useState('')
  const [buscando, setBuscando] = useState(false)
  const [erroBusca, setErroBusca] = useState<string | null>(null)
  const [lista, setLista] = useState<ListaAberta | null>(null)
  const [linhas, setLinhas] = useState<{ inicio: number; itens: Linha[] }>({ inicio: 0, itens: [] })
  /** Item em foco. O id manda; a posição muda quando o scan reordena a lista. */
  const [foco, setFoco] = useState<{ id: number; indice: number } | null>(null)
  const [versao, setVersao] = useState(0)
  const [rolando, setRolando] = useState(false)
  const caixa = useRef<HTMLDivElement>(null)
  const campoBusca = useRef<HTMLInputElement>(null)
  const janela = useJanela(caixa, ALTURA, lista?.linhas ?? 0)
  const { mostrar } = janela

  const escaneando = progresso.situacao === 'escaneando' || progresso.situacao === 'pausado'

  // ---- Abrir a lista ----
  // Só um pedido por vez. Se chegar outro no meio, vale o mais novo: sem isso, um scan
  // rápido empilharia pedidos mais depressa do que o Rust responde.
  const pedido = useRef<{ rodando: boolean; proximo: Consulta | null }>({
    rodando: false,
    proximo: null,
  })
  const aberta = useRef<Consulta | null>(null)

  const carregar = useCallback(
    async (consulta: Consulta) => {
      const fila = pedido.current
      fila.proximo = consulta
      if (fila.rodando) return
      fila.rodando = true
      while (fila.proximo) {
        const atual: Consulta = fila.proximo
        fila.proximo = null
        try {
          const nova = await api.abrirLista(atual)
          aberta.current = atual
          setLista(nova)
          setErroBusca(null)
          setVersao((v) => v + 1)
        } catch (erro) {
          if (atual.busca) setErroBusca(String(erro))
          else aoFalhar(erro)
        }
      }
      fila.rodando = false
    },
    [aoFalhar],
  )

  useEffect(() => {
    // Espera a pessoa parar de digitar antes de procurar na árvore inteira.
    const espera = setTimeout(
      () =>
        void carregar({ pasta: destino.pasta, expandidas: [...expandidas], ...ordem, busca }),
      busca ? 150 : 0,
    )
    return () => clearTimeout(espera)
  }, [
    carregar,
    destino.pasta,
    expandidas,
    ordem,
    busca,
    progresso.arquivos,
    progresso.situacao,
    props.mudancas,
  ])

  // Ao trocar de pasta, volta ao topo e destaca o item pedido por outra tela.
  useEffect(() => {
    setBusca('')
    setBuscando(false)
    setFoco(destino.item === null ? null : { id: destino.item, indice: -1 })
    if (caixa.current) caixa.current.scrollTop = 0
  }, [destino])

  // Reencontra o item em foco depois de cada reordenação.
  const idEmFoco = foco?.id
  useEffect(() => {
    if (idEmFoco === undefined || versao === 0) return
    let vale = true
    void api.posicaoNaLista(idEmFoco).then((indice) => {
      if (!vale || indice === null) return
      setFoco((antes) => {
        if (antes?.id !== idEmFoco) return antes
        if (antes.indice === -1) mostrar(indice)
        return antes.indice === indice ? antes : { id: idEmFoco, indice }
      })
    }, aoFalhar)
    return () => {
      vale = false
    }
    // `mostrar` muda a cada render e não precisa disparar a busca.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [idEmFoco, versao, aoFalhar])

  // ---- Ler as linhas visíveis ----
  const { inicio, fim } = janela
  useEffect(() => {
    if (versao === 0) return
    let vale = true
    api.lerLinhas(inicio, fim - inicio).then(
      (itens) => vale && setLinhas({ inicio, itens }),
      aoFalhar,
    )
    return () => {
      vale = false
    }
  }, [inicio, fim, versao, total, aoFalhar])

  const linhaEm = useCallback(
    async (indice: number): Promise<Linha | undefined> =>
      linhas.itens[indice - linhas.inicio] ?? (await api.lerLinhas(indice, 1))[0],
    [linhas],
  )

  // ---- Ações ----
  const executar = useCallback(
    (acao: Promise<Total>) => void acao.then(aoMarcar, aoFalhar),
    [aoMarcar, aoFalhar],
  )
  const alternarMarca = useCallback(
    (linha: Linha) => {
      if (linha.marca === 'herdada')
        aoFalhar('Este item já entra na limpeza junto com a pasta dele.')
      else if (linha.protecao !== 'livre' && !linha.liberado)
        aoFalhar('Este item é protegido. Veja o motivo nos detalhes.')
      else executar(api.marcar([linha.id], linha.marca === 'nenhuma'))
    },
    [aoFalhar, executar],
  )
  const alternarPasta = (id: number, abrir?: boolean) =>
    setExpandidas((antes) => {
      const depois = new Set(antes)
      if (abrir ?? !antes.has(id)) depois.add(id)
      else depois.delete(id)
      return depois
    })
  const entrar = useCallback(
    (linha: Linha) => {
      if (linha.tipo === 'pasta') aoIr({ pasta: linha.id, item: null })
    },
    [aoIr],
  )
  const trilha = lista?.trilha ?? []
  const pai = trilha.at(-2)
  const voltar = () => (pai ? aoIr({ pasta: pai.id, item: destino.pasta }) : props.aoSair())

  const moverFoco = async (indice: number) => {
    const ultimo = (lista?.linhas ?? 0) - 1
    const novo = Math.max(0, Math.min(ultimo, indice))
    const linha = await linhaEm(novo).catch(aoFalhar)
    if (!linha) return
    setFoco({ id: linha.id, indice: novo })
    mostrar(novo)
  }

  const aoClicar = (evento: React.MouseEvent, linha: Linha, indice: number) => {
    if (evento.shiftKey && foco && foco.indice >= 0) {
      executar(api.marcarIntervalo(foco.indice, indice))
      return
    }
    setFoco({ id: linha.id, indice })
    if (evento.ctrlKey) alternarMarca(linha)
    caixa.current?.focus({ preventScroll: true })
  }

  const aoTeclarNaLista = async (evento: KeyboardEvent) => {
    const alvo = evento.target as HTMLElement
    const emCampo = alvo instanceof HTMLInputElement && alvo.type === 'text'
    if (evento.ctrlKey && evento.key.toLowerCase() === 'f') {
      evento.preventDefault()
      props.aoBuscar()
      setBuscando(true)
      // Espera o campo aparecer na janela estreita.
      requestAnimationFrame(() => campoBusca.current?.select())
      return
    }
    if (!ativo || evento.altKey) return
    if (emCampo) {
      if (alvo !== campoBusca.current) return
      if (evento.key === 'Escape') {
        setBusca('')
        setBuscando(false)
        caixa.current?.focus()
      } else if (evento.key === 'ArrowDown' || evento.key === 'Enter') {
        evento.preventDefault()
        caixa.current?.focus()
        await moverFoco(0)
      }
      return
    }
    // Num botão em foco, Enter e Espaço são do botão.
    if (alvo.closest('button') && (evento.key === 'Enter' || evento.key === ' ')) return

    if (evento.ctrlKey) {
      if (evento.key.toLowerCase() === 'a') {
        evento.preventDefault()
        executar(api.marcarTudo())
      }
      return
    }
    const indice = foco?.indice ?? -1
    const pagina = Math.max(1, janela.visiveis - 2)
    const saltos: Record<string, number> = {
      ArrowDown: indice + 1,
      ArrowUp: indice - 1,
      PageDown: indice + pagina,
      PageUp: indice - pagina,
      Home: 0,
      End: Infinity,
    }
    const salto = saltos[evento.key]
    if (salto !== undefined) {
      evento.preventDefault()
      await moverFoco(salto)
      return
    }
    if (evento.key === 'Backspace') {
      evento.preventDefault()
      voltar()
      return
    }
    if (evento.key === 'Escape' && busca) {
      setBusca('')
      return
    }
    if (evento.key === ' ' || evento.key === 'Enter') evento.preventDefault()
    const linha = indice >= 0 ? await linhaEm(indice).catch(aoFalhar) : undefined
    switch (evento.key) {
      case 'Enter':
        if (linha) entrar(linha)
        break
      case ' ':
        if (linha) alternarMarca(linha)
        break
      case 'ArrowRight':
        if (linha?.temFilhos && !busca) alternarPasta(linha.id, true)
        break
      case 'ArrowLeft':
        if (linha && expandidas.has(linha.id)) alternarPasta(linha.id, false)
        break
      case 'Delete':
        // Sem nada marcado, Del vale para o item em foco.
        if (total.itens === 0 && linha) {
          if (linha.protecao !== 'livre' && !linha.liberado) {
            alternarMarca(linha)
            return
          }
          aoMarcar(await api.marcar([linha.id], true))
        }
        props.aoRevisar()
    }
  }
  const aoTeclar = useRef(aoTeclarNaLista)
  useEffect(() => {
    aoTeclar.current = aoTeclarNaLista
  })
  useEffect(() => {
    const ouvir = (evento: KeyboardEvent) => void aoTeclar.current(evento).catch(aoFalhar)
    addEventListener('keydown', ouvir)
    return () => removeEventListener('keydown', ouvir)
  }, [aoFalhar])

  // ---- Rolagem ----
  const pararDeRolar = useRef(0)
  const aoRolar = () => {
    janela.aoRolar()
    setRolando(true)
    clearTimeout(pararDeRolar.current)
    pararDeRolar.current = window.setTimeout(() => setRolando(false), 700)
  }
  const primeiraVisivel = linhas.itens[janela.primeira - linhas.inicio]
  const totalLinhas = lista?.linhas ?? 0

  const coluna = (campo: Campo, rotulo: string, classe: string) => (
    <button
      className={classe}
      aria-pressed={ordem.campo === campo}
      onClick={() =>
        setOrdem((antes) => ({
          campo,
          // Nome começa de A a Z; tamanho e data começam pelo maior.
          crescente: antes.campo === campo ? !antes.crescente : campo === 'nome',
        }))
      }
    >
      {rotulo}
      {ordem.campo === campo && (ordem.crescente ? ' ↑' : ' ↓')}
    </button>
  )

  const caixaDeBusca = (
    <label className="busca">
      <Icone nome="buscar" tamanho={14} />
      <input
        ref={campoBusca}
        type="text"
        spellCheck={false}
        aria-label="Buscar nesta pasta"
        placeholder="Buscar nesta pasta"
        title="Filtros: size>1gb  ext:mp4  age>6mo"
        value={busca}
        onChange={(evento) => setBusca(evento.target.value)}
        onBlur={() => !busca && setBuscando(false)}
      />
      {busca ? (
        <button aria-label="Limpar busca" onClick={() => setBusca('')}>
          <Icone nome="fechar" tamanho={14} />
        </button>
      ) : (
        <Tecla>Ctrl F</Tecla>
      )}
    </label>
  )
  const nomeDaPasta = trilha.at(-1)?.nome.split('\\').pop() ?? ''
  const discoAtual = props.discos.find((d) => d.raiz[0] === trilha[0]?.nome[0])
  const limpeza = total.itens > 0 && (
    <>
      <strong>{contar(total.itens, 'item', 'itens')} na limpeza</strong>
      <span className="apoio">{tamanho(total.tamanho)}</span>
      <span className="espaco" />
      <button className="botao-texto apoio" onClick={() => executar(api.desmarcarTudo())}>
        Desmarcar tudo
      </button>
      <button className="botao principal" onClick={props.aoRevisar}>
        Revisar limpeza <Tecla>Del</Tecla>
      </button>
    </>
  )

  return (
    <main className="central explorador" hidden={!visivel}>
      <div className="explorador-lista">
        <header>
          <div className="caminho">
            <button className="voltar" aria-label="Voltar" title={pai ? 'Voltar' : 'Ver os discos'} onClick={voltar}>
              <Icone nome="seta-esquerda" tamanho={14} />
            </button>
            <nav className="trilha" aria-label="Caminho">
              {trilha.map((passo, i) => (
                <span key={passo.id}>
                  {i > 0 && <i>/</i>}
                  <button
                    title={passo.nome}
                    disabled={i === trilha.length - 1}
                    onClick={() => aoIr({ pasta: passo.id, item: trilha[i + 1]?.id ?? null })}
                  >
                    {passo.nome}
                  </button>
                </span>
              ))}
            </nav>
            {!estreito && caixaDeBusca}
          </div>
          <div className="titulo">
            {estreito && (
              <button className="voltar" aria-label="Voltar" title={pai ? 'Voltar' : 'Ver os discos'} onClick={voltar}>
                <Icone nome="seta-esquerda" />
              </button>
            )}
            <h1 title={lista?.caminho}>{nomeDaPasta}</h1>
            <span className="titulo-tamanho">{tamanho(lista?.tamanho ?? 0)}</span>
            {estreito ? (
              <span className="rotulo">
                {escaneando
                  ? `${numero(progresso.arquivos)} arquivos…`
                  : discoAtual && `${tamanho(discoAtual.livre, 0)} livres em ${discoAtual.raiz[0]}:`}
              </span>
            ) : (
              <>
                <span className="apoio">
                  {contar(lista?.arquivos ?? 0, 'arquivo', 'arquivos')}
                </span>
                <span className="rotulo fim">
                  {progresso.situacao === 'concluido' &&
                    `${tamanho(progresso.tamanho)} escaneados ${haQuanto(props.fimDoScan)}`}
                  {progresso.situacao === 'cancelado' && 'Scan parado: os totais estão incompletos'}
                </span>
                {!escaneando && (
                  <button className="botao-texto" title="F5" onClick={props.aoEscanearDeNovo}>
                    Escanear de novo
                  </button>
                )}
              </>
            )}
            {estreito && escaneando && (
              <button
                className="botao pequeno fim"
                onClick={() =>
                  void api.pausarScan(progresso.situacao !== 'pausado').catch(aoFalhar)
                }
              >
                {progresso.situacao === 'pausado' ? 'Continuar' : 'Pausar'}
              </button>
            )}
            {estreito && (
              <div className={escaneando ? '' : 'fim'}>
                {buscando || busca ? (
                  caixaDeBusca
                ) : (
                  <button
                    className="botao medio"
                    onClick={() => {
                      setBuscando(true)
                      requestAnimationFrame(() => campoBusca.current?.focus())
                    }}
                  >
                    <Icone nome="buscar" />
                    Buscar<Tecla>Ctrl F</Tecla>
                  </button>
                )}
              </div>
            )}
          </div>
          {(erroBusca || (busca && lista)) && (
            <p className={erroBusca ? 'busca-erro' : 'busca-total'} role="status">
              {erroBusca ??
                `${contar(totalLinhas, 'resultado', 'resultados')} em ${nomeDaPasta} e nas pastas de dentro${
                  lista?.cortada ? ' (só os primeiros)' : ''
                }`}
            </p>
          )}
        </header>

        <div className="colunas">
          {coluna('nome', 'Nome', 'col-nome')}
          <span className="col-parte">Parte da pasta</span>
          {coluna('tamanho', 'Tamanho', 'col-tamanho')}
          {coluna('modificado', 'Modificado', 'col-data')}
        </div>

        <div className="lista-moldura">
          <div
            ref={caixa}
            className="lista"
            role="listbox"
            aria-label={`Itens de ${nomeDaPasta}`}
            aria-multiselectable="true"
            aria-activedescendant={foco ? `item-${foco.id}` : undefined}
            tabIndex={0}
            onScroll={aoRolar}
          >
            {totalLinhas > 0 ? (
              <div style={{ height: totalLinhas * ALTURA, position: 'relative' }}>
                {linhas.itens.map((linha, i) => {
                  const indice = linhas.inicio + i
                  const bloqueado = linha.protecao !== 'livre' && !linha.liberado
                  return (
                    <div
                      key={linha.id}
                      id={`item-${linha.id}`}
                      role="option"
                      aria-selected={linha.marca !== 'nenhuma'}
                      aria-setsize={totalLinhas}
                      aria-posinset={indice + 1}
                      className="linha"
                      data-foco={foco?.id === linha.id}
                      style={{
                        top: indice * ALTURA,
                        paddingLeft: (estreito ? 14 : 16) + linha.nivel * (estreito ? 26 : 28),
                      }}
                      onClick={(evento) => aoClicar(evento, linha, indice)}
                      onDoubleClick={() => entrar(linha)}
                    >
                      <input
                        type="checkbox"
                        tabIndex={-1}
                        aria-label={`Marcar ${linha.nome}`}
                        checked={linha.marca !== 'nenhuma'}
                        disabled={bloqueado || linha.marca === 'herdada' || linha.tipo === 'link'}
                        onChange={() => alternarMarca(linha)}
                        onClick={(evento) => evento.stopPropagation()}
                        onDoubleClick={(evento) => evento.stopPropagation()}
                      />
                      {linha.temFilhos && !busca ? (
                        <button
                          className="abrir"
                          tabIndex={-1}
                          aria-label={expandidas.has(linha.id) ? 'Recolher' : 'Expandir'}
                          aria-expanded={expandidas.has(linha.id)}
                          onClick={(evento) => {
                            evento.stopPropagation()
                            alternarPasta(linha.id)
                          }}
                          onDoubleClick={(evento) => evento.stopPropagation()}
                        >
                          <Icone nome={expandidas.has(linha.id) ? 'seta-baixo' : 'seta-direita'} tamanho={12} />
                        </button>
                      ) : (
                        <span className="abrir" />
                      )}
                      <Selo item={linha} />
                      <span className="linha-nome">
                        <Nome>{linha.nome}</Nome>
                        {busca && <code title={linha.pasta}>{linha.pasta}</code>}
                      </span>
                      <span className="col-parte">
                        <Barra parte={linha.parte} cor={aparencia(linha).cor} altura={8} />
                        <span className="parte-texto">{porcento(linha.parte)}</span>
                      </span>
                      <span className="col-tamanho forte">
                        {linha.tipo === 'link' ? 'Atalho' : tamanho(linha.tamanho)}
                      </span>
                      <span className="col-data">{haQuanto(linha.modificado)}</span>
                    </div>
                  )
                })}
              </div>
            ) : (
              lista && (
                <SemLinhas
                  lista={lista}
                  busca={busca}
                  escaneando={escaneando}
                  pai={pai?.nome.split('\\').pop()}
                  aoVoltar={voltar}
                  aoFalhar={aoFalhar}
                />
              )
            )}
          </div>
          {rolando && totalLinhas > 200 && primeiraVisivel && (
            <>
              <div
                className="bolha"
                style={{ top: `${(janela.primeira / Math.max(1, totalLinhas - 1)) * 88 + 2}%` }}
              >
                {ordem.campo === 'tamanho'
                  ? tamanho(primeiraVisivel.tamanho)
                  : ordem.campo === 'nome'
                    ? primeiraVisivel.nome.slice(0, 12)
                    : haQuanto(primeiraVisivel.modificado)}
              </div>
              <div className="posicao">
                Linhas {numero(janela.primeira + 1)} a{' '}
                {numero(Math.min(totalLinhas, janela.primeira + janela.visiveis))} de{' '}
                {numero(totalLinhas)}
              </div>
            </>
          )}
        </div>
        {!estreito && limpeza && <div className="rodape-limpeza">{limpeza}</div>}
      </div>
      <Detalhes
        id={foco?.id ?? null}
        versao={`${versao}-${total.itens}-${total.tamanho}`}
        estreito={estreito}
        disco={discoAtual}
        limpeza={estreito && limpeza}
        aoMarcar={aoMarcar}
        aoVerNoMapa={props.aoVerNoMapa}
        aoFalhar={aoFalhar}
      />
    </main>
  )
}

function SemLinhas(props: {
  lista: ListaAberta
  busca: string
  escaneando: boolean
  pai?: string
  aoVoltar: () => void
  aoFalhar: (erro: unknown) => void
}) {
  const { lista } = props
  if (props.busca)
    return (
      <div className="estado-lista">
        <strong>Nada encontrado</strong>
        <span className="apoio">
          Tente outro nome ou um filtro, como size&gt;1gb, ext:mp4 ou age&gt;6mo.
        </span>
      </div>
    )
  if (lista.semAcesso)
    return (
      <div className="estado-lista quente">
        <span className="selo" style={{ width: 44, height: 44 }}>
          <Icone nome="alerta" tamanho={25} />
        </span>
        <strong>O Windows não deixou ler esta pasta</strong>
        <span>O total pode estar menor que o real. Abra como administrador para incluí-la.</span>
        <button
          className="botao"
          onClick={() => void api.reabrirComoAdministrador().catch(props.aoFalhar)}
        >
          Reabrir como administrador
        </button>
      </div>
    )
  if (props.escaneando) return <div className="estado-lista apoio">Lendo esta pasta…</div>
  return (
    <div className="estado-lista">
      <span className="selo" style={{ width: 44, height: 44, color: 'var(--cor-texto-rotulo)' }}>
        <Icone nome="pasta" tamanho={25} />
      </span>
      <strong>Esta pasta está vazia</strong>
      <span className="apoio">{lista.caminho}</span>
      {props.pai && (
        <button className="botao" onClick={props.aoVoltar}>
          Voltar para {props.pai}
        </button>
      )}
    </div>
  )
}
