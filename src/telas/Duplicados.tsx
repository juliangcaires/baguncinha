import { useCallback, useEffect, useRef, useState } from 'react'
import {
  api,
  type Duplicados as Dados,
  type Grupo,
  type ProgressoDuplicados,
  type Total,
} from '../api'
import { Barra, Tecla, useJanela } from '../componentes'
import { contar, haQuanto, numero, tamanho } from '../formato'
import { Icone, Selo, aparencia } from '../Icone'

const ALTURA = 64
const ABRE_AQUI = ['pdf', 'mp3', 'wav', 'flac', 'ogg', 'm4a', 'jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'tif', 'tiff', 'heic']

const nomeDo = (grupo: Grupo) => grupo.copias[0]!.nome
/** Todas as cópias menos uma já estão na limpeza. */
const resolvido = (grupo: Grupo) =>
  grupo.copias.filter((copia) => copia.marca === 'nenhuma').length <= 1

interface Props {
  ativo: boolean
  terminou: boolean
  sessao: number
  busca: ProgressoDuplicados | null
  mudancas: number
  total: Total
  aoComecar: (progresso: ProgressoDuplicados) => void
  aoMarcar: (total: Total) => void
  aoRevisar: () => void
  aoSaberDesperdicio: (bytes: number) => void
  aoFalhar: (erro: unknown) => void
}

export function Duplicados(props: Props) {
  const { busca, mudancas, total, aoFalhar, aoSaberDesperdicio } = props
  /** `undefined` é "ainda lendo"; `null` é "a busca nunca foi feita". */
  const [dados, setDados] = useState<Dados | null | undefined>(undefined)

  useEffect(() => {
    let vale = true
    api.gruposDuplicados().then((novos) => {
      if (!vale) return
      setDados(novos)
      if (novos) aoSaberDesperdicio(novos.desperdicio)
    }, aoFalhar)
    return () => {
      vale = false
    }
  }, [mudancas, total, aoFalhar, aoSaberDesperdicio])

  const procurar = () => {
    props.aoComecar({ sessao: props.sessao, feito: 0, total: 0, terminou: false })
    void api.procurarDuplicados().catch(aoFalhar)
  }

  if (busca)
    return (
      <Estado titulo="Procurando duplicados">
        <p>Comparando o conteúdo dos arquivos. Você pode usar as outras telas enquanto isso.</p>
        <div className="progresso-largo" role="status">
          {busca.total > 0 ? (
            <Barra parte={busca.feito / busca.total} altura={8} />
          ) : (
            <span className="barra sem-fim" />
          )}
          <span className="apoio">
            {busca.total > 0
              ? `${tamanho(busca.feito)} de ${tamanho(busca.total)}`
              : 'Separando os candidatos…'}
          </span>
        </div>
        <button className="botao" onClick={() => void api.cancelarDuplicados().catch(aoFalhar)}>
          Parar
        </button>
      </Estado>
    )
  if (dados === undefined) return <main className="central" />
  if (!dados)
    return (
      <Estado titulo="Procurar arquivos repetidos">
        <p>
          Compara o conteúdo de arquivos de 1 MB ou mais. Pastas do sistema, de programas e as
          recriáveis, como node_modules, ficam de fora.
        </p>
        <button className="botao principal" disabled={!props.terminou} onClick={procurar}>
          {props.terminou ? 'Procurar duplicados' : 'Espere o scan terminar'}
        </button>
      </Estado>
    )
  if (dados.grupos.length === 0)
    return (
      <Estado titulo="Nenhum duplicado">
        <p>Não há arquivos repetidos de 1 MB ou mais aqui.</p>
        <button className="botao" onClick={procurar}>
          Procurar de novo
        </button>
      </Estado>
    )

  return <Resultados {...props} dados={dados} />
}

/** Só existe com pelo menos um grupo na tela. */
function Resultados(props: Props & { dados: Dados }) {
  const { dados, total, aoFalhar } = props
  const [atual, setAtual] = useState(0)
  /** Cópia escolhida para ficar em cada grupo. Sem escolha, fica a mais antiga. */
  const [fica, setFica] = useState<Record<number, number>>({})
  const caixa = useRef<HTMLDivElement>(null)
  const { grupos } = dados
  const janela = useJanela(caixa, ALTURA, grupos.length)


  const indice = Math.min(atual, Math.max(0, grupos.length - 1))
  const grupo = grupos[indice]
  const mantida =
    grupo?.copias.find((copia) => copia.id === fica[grupo.indice]) ??
    grupo?.copias.find((copia) => resolvido(grupo) && copia.marca === 'nenhuma') ??
    grupo?.copias[0]

  const irPara = useCallback(
    (novo: number) => {
      const limite = Math.max(0, Math.min(grupos.length - 1, novo))
      setAtual(limite)
      janela.mostrar(limite)
    },
    [grupos.length, janela],
  )
  const porNaLimpeza = () => {
    if (!grupo || !mantida) return
    void api.marcarCopias(grupo.indice, mantida.id).then((novo) => {
      props.aoMarcar(novo)
      irPara(indice + 1)
    }, aoFalhar)
  }
  const podeReproduzir =
    !!mantida && (mantida.categoria === 'Vídeo' || ABRE_AQUI.includes(mantida.extensao))
  const reproduzir = () => mantida && void api.reproduzir(mantida.id).catch(aoFalhar)

  const aoTeclar = useRef<(evento: KeyboardEvent) => void>(() => {})
  useEffect(() => {
    aoTeclar.current = (evento) => {
      if (!props.ativo || !grupo || evento.ctrlKey || evento.altKey) return
      const noBotao = (evento.target as HTMLElement).closest('button, input')
      if (evento.key === 'ArrowDown' && !noBotao?.matches('input')) irPara(indice + 1)
      else if (evento.key === 'ArrowUp' && !noBotao?.matches('input')) irPara(indice - 1)
      else if (evento.key === 'Enter' && !noBotao?.matches('button')) {
        if (!evento.repeat) porNaLimpeza()
      } else if (evento.key === ' ' && !noBotao && podeReproduzir) reproduzir()
      else return
      evento.preventDefault()
    }
  })
  useEffect(() => {
    const ouvir = (evento: KeyboardEvent) => aoTeclar.current(evento)
    addEventListener('keydown', ouvir)
    return () => removeEventListener('keydown', ouvir)
  }, [])

  if (!grupo || !mantida) return null
  const outras = grupo.copias.length - 1
  return (
    <main className="central pagina duplicados">
      <header>
        <h1>Duplicados</h1>
        <span className="titulo-tamanho">{tamanho(dados.desperdicio)}</span>
        <span className="apoio cortar">
          desperdiçados em {contar(dados.total, 'grupo', 'grupos')}
          {dados.total > grupos.length && `, mostrando os ${numero(grupos.length)} maiores`}
        </span>
        <div className="acoes fim">
          {total.itens > 0 && (
            <button className="botao contorno" onClick={props.aoRevisar}>
              Revisar limpeza<Tecla>Del</Tecla>
            </button>
          )}
          <button
            className="botao"
            title="Põe na limpeza todas as cópias, menos a mais antiga de cada grupo"
            onClick={() => {
              setFica({})
              void api.manterMaisAntigas().then(props.aoMarcar, aoFalhar)
            }}
          >
            Manter sempre a mais antiga
          </button>
        </div>
      </header>
      <div className="duplicados-corpo">
        <section className="cartao grupos" aria-label="Grupos">
          <div className="grupos-titulo">
            <span>Arquivo</span>
            <span>Desperdício</span>
          </div>
          <div className="grupos-lista" ref={caixa} onScroll={janela.aoRolar}>
            <div style={{ height: grupos.length * ALTURA, position: 'relative' }}>
              {grupos.slice(janela.inicio, janela.fim).map((item, i) => {
                const posicao = janela.inicio + i
                return (
                  <button
                    key={item.indice}
                    className="grupo"
                    aria-pressed={posicao === indice}
                    style={{ top: posicao * ALTURA }}
                    onClick={(evento) => {
                      setAtual(posicao)
                      // Solta o foco para Enter valer "Pôr na limpeza".
                      evento.currentTarget.blur()
                    }}
                  >
                    <Selo item={item.copias[0]!} tamanho={36} />
                    <span>
                      <span className="cortar">{nomeDo(item)}</span>
                      <span className="rotulo">
                        {item.copias.length} cópias{resolvido(item) && ', na limpeza'}
                      </span>
                    </span>
                    <strong>{tamanho(item.tamanho * (item.copias.length - 1))}</strong>
                  </button>
                )
              })}
            </div>
          </div>
        </section>
        <section className="cartao grupo-aberto">
          <div className="previa">
            <span className="previa-icone" style={{ color: aparencia(mantida).cor }}>
              <Icone nome={aparencia(mantida).icone} tamanho={56} />
            </span>
            <div>
              <h2 title={nomeDo(grupo)}>{nomeDo(grupo)}</h2>
              <span className="apoio">
                {mantida.extensao ? `Arquivo ${mantida.extensao.toUpperCase()}` : 'Arquivo'}
              </span>
              <span className="apoio">
                {grupo.copias.length} cópias de {tamanho(grupo.tamanho)}, conteúdo idêntico (BLAKE3)
              </span>
              <span className="espaco" />
              <div className="acoes">
                {podeReproduzir && (
                  <button className="botao contorno" onClick={reproduzir}>
                    {mantida.categoria === 'Vídeo' ? 'Reproduzir' : 'Abrir'}
                    <Tecla>Espaço</Tecla>
                  </button>
                )}
                <button
                  className="botao contorno"
                  onClick={() => void api.abrirPasta(mantida.id).catch(aoFalhar)}
                >
                  Abrir pasta
                </button>
              </div>
            </div>
          </div>
          <h3>Qual cópia fica?</h3>
          <div className="copias">
            {grupo.copias.map((copia) => {
              const escolhida = copia.id === mantida.id
              return (
                <label key={copia.id} data-escolhida={escolhida}>
                  <input
                    type="radio"
                    name="manter"
                    checked={escolhida}
                    onChange={() => setFica({ ...fica, [grupo.indice]: copia.id })}
                  />
                  <span>
                    <span className="cortar">{copia.nome}</span>
                    <code className="cortar" title={copia.pasta}>
                      {copia.pasta}
                    </code>
                  </span>
                  <span className="apoio" title="Quando esta cópia foi criada">
                    {haQuanto(copia.criado)}
                  </span>
                  <strong>
                    {escolhida
                      ? 'Manter'
                      : copia.marca === 'nenhuma'
                        ? 'Vai para a Lixeira'
                        : 'Na limpeza'}
                  </strong>
                </label>
              )
            })}
          </div>
          <p className="apoio">
            Sugerimos a cópia mais antiga. Uma cópia sempre fica: não dá para marcar todas.
          </p>
          <div className="espaco" />
          <div className="acoes">
            <strong>
              {contar(outras, 'cópia', 'cópias')}, {tamanho(grupo.tamanho * outras)}
            </strong>
            <button className="botao discreto alto fim" onClick={() => irPara(indice + 1)}>
              Pular grupo
            </button>
            <button className="botao principal alto" onClick={porNaLimpeza}>
              Pôr na limpeza e seguir<Tecla>Enter</Tecla>
            </button>
          </div>
        </section>
      </div>
    </main>
  )
}

function Estado({ titulo, children }: { titulo: string; children: React.ReactNode }) {
  return (
    <main className="central estado-central">
      <span className="selo" style={{ width: 44, height: 44, color: 'var(--cor-lilas)' }}>
        <Icone nome="duplicados" tamanho={25} />
      </span>
      <h1>{titulo}</h1>
      {children}
    </main>
  )
}
