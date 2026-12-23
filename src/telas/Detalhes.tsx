import { useEffect, useState, type ReactNode } from 'react'
import { api, type Detalhes as Dados, type Disco, type Total } from '../api'
import { Barra } from '../componentes'
import { contar, haQuanto, numero, porcento, tamanho } from '../formato'
import { Icone, Selo, aparencia } from '../Icone'

export function Detalhes(props: {
  id: number | null
  /** Muda quando os dados podem ter mudado. */
  versao: string
  estreito: boolean
  disco?: Disco
  /** Na janela estreita, o rodapé de limpeza fica dentro deste cartão. */
  limpeza: ReactNode
  aoMarcar: (total: Total) => void
  aoVerNoMapa: (id: number) => void
  aoFalhar: (erro: unknown) => void
}) {
  const { id, versao, estreito, aoFalhar } = props
  const [dados, setDados] = useState<Dados | null>(null)
  const [recolhido, setRecolhido] = useState(false)

  useEffect(() => {
    if (id === null) {
      setDados(null)
      return
    }
    let vale = true
    api.detalhes(id).then(
      (novos) => vale && setDados(novos),
      // O item pode ter acabado de ir para a Lixeira.
      () => vale && setDados(null),
    )
    return () => {
      vale = false
    }
  }, [id, versao])

  const abrirPasta = () => dados && void api.abrirPasta(dados.id).catch(aoFalhar)

  if (estreito) {
    if (!dados && !props.limpeza) return null
    return (
      <section className="detalhes-cartao" aria-label="Detalhes">
        {dados && (
          <div className="detalhes-linha">
            <Selo item={dados} tamanho={40} />
            <div className="detalhes-resumo">
              <div className="cortar">
                <strong>{dados.nome}</strong>{' '}
                <span className="apoio">
                  {tamanho(dados.tamanho)}
                  {dados.tipo === 'pasta' && `, ${contar(dados.arquivos, 'arquivo', 'arquivos')}`},{' '}
                  {haQuanto(dados.modificado)}
                </span>
              </div>
              <code className="fim-visivel" title={dados.caminho}>
                <bdi>{dados.caminho}</bdi>
              </code>
            </div>
            <button className="botao contorno" onClick={abrirPasta}>
              Abrir pasta
            </button>
            <button
              className="botao-icone grande"
              aria-label={recolhido ? 'Mostrar mais' : 'Recolher detalhes'}
              aria-expanded={!recolhido}
              onClick={() => setRecolhido(!recolhido)}
            >
              <Icone nome={recolhido ? 'seta-direita' : 'seta-baixo'} />
            </button>
          </div>
        )}
        {dados && !recolhido && <Situacao dados={dados} {...props} />}
        {props.limpeza && <div className="detalhes-limpeza">{props.limpeza}</div>}
      </section>
    )
  }

  if (!dados)
    return (
      <aside className="detalhes" aria-label="Detalhes">
        <p className="rotulo">Clique num item para ver os detalhes.</p>
      </aside>
    )

  const maior = dados.maiores[0]?.tamanho ?? 1
  const usado = props.disco ? props.disco.total - props.disco.livre : 0
  const marcado = dados.marca !== 'nenhuma'
  const podeMarcar =
    dados.tipo !== 'link' &&
    dados.marca !== 'herdada' &&
    (dados.protecao === 'livre' || dados.liberado)
  return (
    <aside className="detalhes" aria-label="Detalhes">
      <div className="detalhes-rolagem">
        <div className="detalhes-topo">
          <Selo item={dados} tamanho={44} />
          <div>
            <h2 title={dados.nome}>{dados.nome}</h2>
            <span className="apoio">{descrever(dados)}</span>
          </div>
        </div>
        <div>
          <div className="destaque">{tamanho(dados.tamanho)}</div>
          <div className="apoio">
            {porcento(dados.parteDaPasta)} de {dados.pasta.split('\\').pop()}
            {usado > 0 && `, ${porcento(dados.tamanho / usado, 1)} do disco usado`}
          </div>
        </div>
        <dl>
          {dados.tipo === 'pasta' && (
            <>
              <dt>Arquivos</dt>
              <dd>{numero(dados.arquivos)}</dd>
              <dt>Pastas</dt>
              <dd>{numero(dados.pastas)}</dd>
            </>
          )}
          <dt>Modificado</dt>
          <dd title={new Date(dados.modificado * 1000).toLocaleString('pt-BR')}>
            {haQuanto(dados.modificado)}
          </dd>
        </dl>
        <div className="cartao-caminho">
          <div>
            Caminho
            <button onClick={() => void navigator.clipboard.writeText(dados.caminho).catch(aoFalhar)}>
              Copiar
            </button>
          </div>
          <code>{dados.caminho}</code>
        </div>
        <Situacao dados={dados} {...props} />
        {dados.maiores.length > 0 && (
          <div className="pesa">
            <span className="rotulo">O que pesa aqui dentro</span>
            {dados.maiores.map((pedaco) => (
              <div key={pedaco.id}>
                <span className="cortar" title={pedaco.nome}>
                  {pedaco.nome}
                </span>
                <Barra parte={pedaco.tamanho / maior} cor={aparencia(dados).cor} />
                <span>{tamanho(pedaco.tamanho)}</span>
              </div>
            ))}
          </div>
        )}
      </div>
      <div className="detalhes-acoes">
        {podeMarcar && (
          <button
            className="botao alto"
            onClick={() => void api.marcar([dados.id], !marcado).then(props.aoMarcar, aoFalhar)}
          >
            {marcado ? 'Tirar da limpeza' : 'Pôr na limpeza'}
          </button>
        )}
        {dados.marca === 'herdada' && (
          <p className="rotulo">Entra na limpeza junto com a pasta dele.</p>
        )}
        <div className="acoes iguais">
          <button className="botao contorno alto" onClick={abrirPasta}>
            Abrir pasta
          </button>
          {dados.tipo === 'pasta' && (
            <button
              className="botao contorno alto"
              disabled={dados.tamanho === 0}
              onClick={() => props.aoVerNoMapa(dados.id)}
            >
              Ver no mapa
            </button>
          )}
        </div>
      </div>
    </aside>
  )
}

/** O aviso sobre apagar o item: pode sem medo, protegido ou sem acesso. */
function Situacao(props: {
  dados: Dados
  aoMarcar: (total: Total) => void
  aoFalhar: (erro: unknown) => void
}) {
  const { dados } = props
  if (dados.protecao !== 'livre' && !dados.liberado)
    return (
      <div className="cartao-situacao">
        <span>{dados.motivoDaProtecao}</span>
        {dados.protecao === 'protegido' ? (
          <Liberar key={dados.id} {...props} />
        ) : (
          <button
            className="botao medio"
            onClick={() => void api.abrirLimpezaDeDisco().catch(props.aoFalhar)}
          >
            Abrir Limpeza de Disco
          </button>
        )}
      </div>
    )
  if (dados.semAcesso)
    return (
      <div className="alerta">
        O Windows não deixou ler tudo aqui. O total pode estar menor que o real.
      </div>
    )
  if (dados.lixo)
    return (
      <div className="cartao-limpavel">
        <strong>Pode apagar sem perder trabalho.</strong> {dados.lixo.comoVolta}
      </div>
    )
  return null
}

function Liberar(props: {
  dados: Dados
  aoMarcar: (total: Total) => void
  aoFalhar: (erro: unknown) => void
}) {
  const [aberto, setAberto] = useState(false)
  const [digitado, setDigitado] = useState('')
  const { dados } = props
  if (!aberto)
    return (
      <button className="botao medio" onClick={() => setAberto(true)}>
        Liberar mesmo assim
      </button>
    )
  return (
    <form
      onSubmit={(evento) => {
        evento.preventDefault()
        void api.liberarProtegido(dados.id, digitado).then(props.aoMarcar, props.aoFalhar)
      }}
    >
      <label>
        Digite <strong>{dados.nome}</strong> para liberar e pôr na limpeza
        <input
          type="text"
          autoFocus
          spellCheck={false}
          value={digitado}
          onChange={(evento) => setDigitado(evento.target.value)}
        />
      </label>
      <button className="botao medio perigo" disabled={digitado !== dados.nome}>
        Liberar item protegido
      </button>
    </form>
  )
}

function descrever(dados: Dados): string {
  if (dados.tipo === 'link') return 'Atalho para outra pasta, não ocupa espaço'
  if (dados.lixo?.tipo === 'dependencias') return 'Pasta de dependências'
  if (dados.lixo) return dados.lixo.rotulo
  if (dados.tipo === 'pasta') return 'Pasta'
  return dados.extensao ? `Arquivo ${dados.extensao.toUpperCase()}` : 'Arquivo'
}
