import { listen } from '@tauri-apps/api/event'
import { useCallback, useEffect, useRef, useState } from 'react'
import {
  api,
  type Desfeito,
  type Disco,
  type Progresso,
  type ProgressoDuplicados,
  type Resultado,
  type TipoLixo,
  type Total,
} from './api'
import { BarraTitulo } from './BarraTitulo'
import { Icone } from './Icone'
import { Lateral } from './Lateral'
import { contar, haQuanto } from './formato'
import { Concluida } from './telas/Concluida'
import { Duplicados } from './telas/Duplicados'
import { Explorador, type Destino } from './telas/Explorador'
import { Inicio } from './telas/Inicio'
import { Relatorio } from './telas/Relatorio'
import { Resumo } from './telas/Resumo'
import { Revisao } from './telas/Revisao'
import { Sobre } from './telas/Sobre'

export type Tela = 'explorador' | 'relatorio' | 'resumo' | 'duplicados'
export interface Sessao {
  numero: number
  /** Caminho escaneado, como `C:` ou `C:\Repos`. */
  raiz: string
  inicio: number
}

const VAZIO: Total = { itens: 0, arquivos: 0, tamanho: 0 }

/** `C:\\` e `c:` são o mesmo lugar. */
const semBarra = (caminho: string) => caminho.replace(/\\+$/, '').toLowerCase()

export function App() {
  const [discos, setDiscos] = useState<Disco[]>([])
  const [sessao, setSessao] = useState<Sessao | null>(null)
  const [progresso, setProgresso] = useState<Progresso | null>(null)
  const [fimDoScan, setFimDoScan] = useState(0)
  const [tela, setTelaAtual] = useState<Tela>('explorador')
  /** Tela dos discos aberta por cima de um scan, que continua na memória. */
  const [noInicio, setNoInicio] = useState(false)
  const [relatorioNovo, setRelatorioNovo] = useState(false)
  const [destino, setDestino] = useState<Destino>({ pasta: 0, item: null })
  const [mapaBase, setMapaBase] = useState(0)
  const [total, setTotal] = useState<Total>(VAZIO)
  const [desperdicio, setDesperdicio] = useState<number | null>(null)
  const [buscaDuplicados, setBuscaDuplicados] = useState<ProgressoDuplicados | null>(null)
  const [modal, setModal] = useState<'revisao' | 'sobre' | null>(null)
  const [resultado, setResultado] = useState<Resultado | null>(null)
  const [podeDesfazer, setPodeDesfazer] = useState(false)
  const [aviso, setAviso] = useState<string | null>(null)
  /** Sobe quando a árvore muda por limpeza ou desfazer, para as telas lerem de novo. */
  const [mudancas, setMudancas] = useState(0)

  const setTela = useCallback((nova: Tela) => {
    setTelaAtual(nova)
    setNoInicio(false)
    if (nova === 'relatorio') setRelatorioNovo(false)
  }, [])

  // Os ouvintes de eventos vivem para sempre; a ref dá a eles a sessão atual.
  const numeroAtual = useRef(0)
  // Uma pasta pequena termina antes de `iniciarScan` responder: o último evento fica
  // guardado para não se perder nesse intervalo.
  const ultimoEvento = useRef<Progresso | null>(null)
  /** A pessoa usou o app durante o scan? Então o relatório não troca a tela sozinho. */
  const mexeu = useRef(false)
  const ouvindo = useRef<Promise<unknown>>(Promise.resolve())
  const terminou = progresso?.situacao === 'concluido' || progresso?.situacao === 'cancelado'

  const avisar = useCallback((erro: unknown) => setAviso(String(erro)), [])
  const lerDiscos = useCallback(() => void api.discos().then(setDiscos, avisar), [avisar])

  useEffect(() => {
    lerDiscos()
    const ouvintes = [
      listen<Progresso>('scan', ({ payload }) => {
        ultimoEvento.current = payload
        if (payload.sessao !== numeroAtual.current) return
        setProgresso(payload)
        if (payload.situacao !== 'concluido') return
        setFimDoScan(Date.now() / 1000)
        if (!mexeu.current) setTela('relatorio')
        else setRelatorioNovo(true)
      }),
      listen<ProgressoDuplicados>('duplicados', ({ payload }) => {
        if (payload.sessao !== numeroAtual.current) return
        setBuscaDuplicados(payload.terminou ? null : payload)
        if (payload.terminou) setMudancas((n) => n + 1)
      }),
    ]
    ouvindo.current = Promise.all(ouvintes)
    return () => ouvintes.forEach((ouvinte) => void ouvinte.then((parar) => parar()))
  }, [lerDiscos, setTela])

  useEffect(() => {
    const marcar = () => {
      mexeu.current = true
    }
    addEventListener('pointerdown', marcar)
    addEventListener('keydown', marcar)
    return () => {
      removeEventListener('pointerdown', marcar)
      removeEventListener('keydown', marcar)
    }
  }, [])

  useEffect(() => {
    if (!aviso) return
    const espera = setTimeout(() => setAviso(null), 7000)
    return () => clearTimeout(espera)
  }, [aviso])

  const escanear = useCallback(
    async (caminho: string) => {
      try {
        await ouvindo.current
        const { sessao: numero, raiz } = await api.iniciarScan(caminho)
        numeroAtual.current = numero
        mexeu.current = false
        setRelatorioNovo(false)
        setSessao({ numero, raiz, inicio: Date.now() })
        const jaChegou = ultimoEvento.current?.sessao === numero ? ultimoEvento.current : null
        setProgresso(
          jaChegou ?? {
            sessao: numero,
            situacao: 'escaneando',
            arquivos: 0,
            pastas: 0,
            tamanho: 0,
            pastaAtual: raiz,
          },
        )
        const direto = jaChegou?.situacao === 'concluido'
        if (direto) setFimDoScan(Date.now() / 1000)
        setTotal(VAZIO)
        setDesperdicio(null)
        setBuscaDuplicados(null)
        setDestino({ pasta: 0, item: null })
        setMapaBase(0)
        setTela(direto ? 'relatorio' : 'explorador')
        lerDiscos()
      } catch (erro) {
        avisar(erro)
      }
    },
    [avisar, lerDiscos, setTela],
  )

  const abriuInicial = useRef(false)
  useEffect(() => {
    if (abriuInicial.current) return
    abriuInicial.current = true
    void api.pastaInicial().then((pasta) => pasta && void escanear(pasta), avisar)
  }, [avisar, escanear])

  /** Escolher o que já está na memória mostra a análise pronta. Refazer é com F5. */
  const analisar = useCallback(
    async (caminho: string) => {
      const igual = sessao && semBarra(sessao.raiz) === semBarra(caminho)
      if (!igual || progresso?.situacao === 'cancelado') return escanear(caminho)
      if (progresso?.situacao !== 'concluido') return setTela('explorador')
      setTela('relatorio')
      setAviso(`Análise feita ${haQuanto(fimDoScan)}. Para refazer, use Escanear de novo (F5).`)
    },
    [escanear, fimDoScan, progresso, sessao, setTela],
  )

  const escolherPasta = useCallback(async () => {
    try {
      const pasta = await api.escolherPasta()
      if (pasta) await analisar(pasta)
    } catch (erro) {
      avisar(erro)
    }
  }, [analisar, avisar])

  const escanearDeNovo = useCallback(() => {
    if (sessao) void escanear(sessao.raiz)
  }, [escanear, sessao])

  const revisar = useCallback(() => {
    if (sessao && !terminou) setAviso('Espere o scan terminar para revisar a limpeza.')
    else setModal('revisao')
  }, [sessao, terminou])

  const revisarLixo = useCallback(
    async (tipo: TipoLixo | null) => {
      try {
        setTotal(await api.marcarLixo(tipo))
        revisar()
      } catch (erro) {
        avisar(erro)
      }
    },
    [avisar, revisar],
  )

  const revisarItens = useCallback(
    async (ids: number[]) => {
      try {
        setTotal(await api.marcar(ids, true))
        revisar()
      } catch (erro) {
        avisar(erro)
      }
    },
    [avisar, revisar],
  )

  const aoLimpar = useCallback(
    (novo: Resultado) => {
      setModal(null)
      setResultado(novo)
      if (novo.itens > 0) setPodeDesfazer(true)
      void api.marcar([], true).then(setTotal, avisar)
      setMudancas((n) => n + 1)
      lerDiscos()
    },
    [avisar, lerDiscos],
  )

  const desfazer = useCallback(async () => {
    try {
      const volta: Desfeito = await api.desfazer()
      setPodeDesfazer(volta.falhas.length > 0)
      setResultado(null)
      setMudancas((n) => n + 1)
      lerDiscos()
      const partes = [`${contar(volta.itens, 'item voltou', 'itens voltaram')} para o lugar.`]
      const falha = volta.falhas[0]
      if (falha)
        partes.push(
          `${contar(volta.falhas.length, 'não voltou', 'não voltaram')}: ${falha.caminho} ${falha.motivo}.`,
        )
      if (volta.escanearDeNovo) partes.push('Escaneie de novo para atualizar a lista.')
      setAviso(partes.join(' '))
    } catch (erro) {
      avisar(erro)
    }
  }, [avisar, lerDiscos])

  useEffect(() => {
    const aoTeclar = (evento: KeyboardEvent) => {
      const digitando = evento.target instanceof HTMLInputElement && evento.target.type === 'text'
      const ctrl = evento.ctrlKey && !evento.altKey
      const tecla = evento.key.toLowerCase()
      // Recarregar a página perderia o estado da tela.
      if (evento.key === 'F5' || (ctrl && tecla === 'r')) {
        evento.preventDefault()
        if (!modal && !resultado && !evento.repeat) escanearDeNovo()
      } else if (ctrl && tecla === 'z' && !digitando && podeDesfazer && modal !== 'revisao') {
        evento.preventDefault()
        if (!evento.repeat) void desfazer()
      } else if (evento.key === 'Delete' && !digitando && !modal && !resultado) {
        // No Explorador, Del também marca o item em foco; quem cuida disso é a tela.
        if (sessao && !noInicio && tela !== 'explorador') revisar()
      }
    }
    const semMenu = (evento: MouseEvent) => {
      if (!(evento.target instanceof HTMLInputElement)) evento.preventDefault()
    }
    addEventListener('keydown', aoTeclar)
    addEventListener('contextmenu', semMenu)
    return () => {
      removeEventListener('keydown', aoTeclar)
      removeEventListener('contextmenu', semMenu)
    }
  }, [desfazer, escanearDeNovo, modal, noInicio, podeDesfazer, resultado, revisar, sessao, tela])

  const abrir = (pasta: number, item: number | null = null) => {
    setDestino({ pasta, item })
    setTela('explorador')
  }

  return (
    <div className="app">
      <BarraTitulo aoAbrirSobre={() => setModal('sobre')} />
      <div className="corpo">
        <Lateral
          tela={sessao && noInicio ? null : tela}
          relatorioNovo={relatorioNovo}
          discos={discos}
          sessao={sessao}
          progresso={progresso}
          itensNaLimpeza={total.itens}
          desperdicio={desperdicio}
          aoTrocarTela={setTela}
          aoAbrirLimpeza={revisar}
          aoEscanear={(caminho) => void analisar(caminho)}
          aoEscolherPasta={() => void escolherPasta()}
          aoFalhar={avisar}
        />
        {(!sessao || !progresso || noInicio) && (
          <Inicio
            discos={discos}
            escaneado={sessao && sessao.raiz}
            aoVoltar={() => setNoInicio(false)}
            aoEscanear={(caminho) => void analisar(caminho)}
            aoEscolherPasta={() => void escolherPasta()}
          />
        )}
        {sessao && progresso && (
          <>
            {/* Continua montado para guardar a posição e as pastas abertas. */}
            <Explorador
              key={sessao.numero}
              visivel={tela === 'explorador' && !noInicio}
              ativo={tela === 'explorador' && !noInicio && !modal && !resultado}
              destino={destino}
              aoIr={setDestino}
              aoSair={() => setNoInicio(true)}
              aoEscanearDeNovo={escanearDeNovo}
              progresso={progresso}
              fimDoScan={fimDoScan}
              mudancas={mudancas}
              discos={discos}
              total={total}
              aoMarcar={setTotal}
              aoRevisar={revisar}
              aoVerNoMapa={(id) => {
                setMapaBase(id)
                setTela('resumo')
              }}
              aoBuscar={() => setTela('explorador')}
              aoFalhar={avisar}
            />
            {tela === 'relatorio' && !noInicio && (
              <Relatorio
                key={`relatorio-${sessao.numero}`}
                sessao={sessao}
                terminou={terminou}
                mudancas={mudancas}
                disco={discos.find((disco) => disco.raiz[0] === sessao.raiz[0])}
                desperdicio={desperdicio}
                aoAbrir={abrir}
                aoRevisarItens={(ids) => void revisarItens(ids)}
                aoVerDuplicados={() => setTela('duplicados')}
                aoEscanearDeNovo={escanearDeNovo}
                aoFalhar={avisar}
              />
            )}
            {tela === 'resumo' && !noInicio && (
              <Resumo
                key={`resumo-${sessao.numero}`}
                sessao={sessao}
                terminou={terminou}
                progresso={progresso}
                mudancas={mudancas}
                mapaBase={mapaBase}
                aoMudarBase={setMapaBase}
                aoAbrir={abrir}
                aoRevisarLixo={(tipo) => void revisarLixo(tipo)}
                aoEscanearDeNovo={escanearDeNovo}
                aoFalhar={avisar}
              />
            )}
            {tela === 'duplicados' && !noInicio && (
              <Duplicados
                key={`duplicados-${sessao.numero}`}
                ativo={!modal && !resultado}
                terminou={terminou}
                busca={buscaDuplicados}
                mudancas={mudancas}
                total={total}
                aoComecar={setBuscaDuplicados}
                sessao={sessao.numero}
                aoMarcar={setTotal}
                aoRevisar={revisar}
                aoSaberDesperdicio={setDesperdicio}
                aoFalhar={avisar}
              />
            )}
          </>
        )}
      </div>

      {modal === 'revisao' && (
        <Revisao
          temScan={!!sessao}
          aoMarcar={setTotal}
          aoFechar={() => {
            setModal(null)
            setMudancas((n) => n + 1)
          }}
          aoVerSugestoes={() => {
            setModal(null)
            setTela('resumo')
          }}
          aoLimpar={aoLimpar}
        />
      )}
      {modal === 'sobre' && <Sobre aoFechar={() => setModal(null)} />}
      {resultado && (
        <Concluida
          resultado={resultado}
          aoDesfazer={desfazer}
          aoFechar={() => setResultado(null)}
          aoFalhar={avisar}
        />
      )}
      {aviso && (
        <div className="aviso" role="status">
          <span>{aviso}</span>
          <button className="botao-icone" aria-label="Fechar aviso" onClick={() => setAviso(null)}>
            <Icone nome="fechar" />
          </button>
        </div>
      )}
    </div>
  )
}
