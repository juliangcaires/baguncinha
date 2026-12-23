import { useEffect, useRef, useState } from 'react'
import {
  api,
  type Fatia,
  type GrupoDeLixo,
  type Mapa,
  type Progresso,
  type Resumo as Dados,
  type TipoLixo,
} from '../api'
import type { Sessao } from '../App'
import { Barra, Tecla, useTamanhoDe } from '../componentes'
import { contar, tamanho } from '../formato'
import { Icone, Selo } from '../Icone'
import { dividirArea } from '../mapa'

// Tons próprios do Resumo, tirados de design/telas/02-resumo.html.
const CORES_DO_MAPA = ['#5B2FB0', '#4A2A8C', '#6E3BB8', '#7A3A96', '#4F35A0', '#4B4270']
const CORES_DO_SISTEMA = ['#3F3D48', '#2C2B32', '#35333D']
const COR_DE_OUTROS = '#2F2D36'
const CORES_DOS_TIPOS: Record<string, string> = {
  'Jogos e apps': '#7F55F7',
  Vídeo: '#9B6BFF',
  'Código e pacotes': '#CBAAFF',
  'Imagem e 3D': '#DB8CFF',
  Sistema: '#6B6875',
  Compactados: '#F0E6FF',
  Documentos: '#5A2FB8',
  Outros: '#45434E',
}
const CORES_DAS_IDADES = ['#F0E6FF', '#CBAAFF', '#9B6BFF', '#7F55F7', '#5A2FB8']

const LIXO: Record<TipoLixo, { nome: string; icone: string }> = {
  dependencias: { nome: 'node_modules', icone: 'dependencias' },
  cacheDeBuild: { nome: 'Caches', icone: 'caches' },
  saidaDeCompilacao: { nome: 'Saída de compilação', icone: 'codigo' },
  instaladorAntigo: { nome: 'Instaladores antigos', icone: 'aplicativo' },
  temporario: { nome: 'Arquivos temporários', icone: 'temporarios' },
}

export function Resumo(props: {
  sessao: Sessao
  terminou: boolean
  progresso: Progresso
  mudancas: number
  mapaBase: number
  aoMudarBase: (id: number) => void
  aoAbrir: (pasta: number, item?: number | null) => void
  aoRevisarLixo: (tipo: TipoLixo | null) => void
  aoEscanearDeNovo: () => void
  aoFalhar: (erro: unknown) => void
}) {
  const { terminou, progresso, mudancas, mapaBase, aoFalhar } = props
  const [dados, setDados] = useState<Dados | null>(null)
  const [mapa, setMapa] = useState<Mapa | null>(null)
  const [porIdade, setPorIdade] = useState(false)
  const [semAcesso, setSemAcesso] = useState<string[] | null>(null)
  // Durante o scan, refaz a conta a cada 100 mil arquivos: percorre a árvore toda.
  const etapa = terminou ? 'fim' : Math.floor(progresso.arquivos / 100_000)

  useEffect(() => {
    let vale = true
    api.resumo().then((novos) => vale && setDados(novos), aoFalhar)
    api.mapa(mapaBase).then((novo) => vale && setMapa(novo), aoFalhar)
    return () => {
      vale = false
    }
  }, [etapa, mudancas, mapaBase, aoFalhar])

  const nome = props.sessao.raiz.split('\\').pop()
  const paraLimpar = dados?.limpeza.reduce((soma, grupo) => soma + grupo.tamanho, 0) ?? 0
  const fatias = (porIdade ? dados?.idades : dados?.tipos) ?? []

  return (
    <main className="central pagina">
      <header>
        <h1>Resumo de {nome}</h1>
        <span className="apoio">
          {tamanho(dados?.tamanho ?? 0)} em {contar(dados?.arquivos ?? 0, 'arquivo', 'arquivos')}
          {!terminou && ' até agora'}
        </span>
        <button className="botao fim" onClick={props.aoEscanearDeNovo}>
          <Icone nome="escanear" />
          Escanear de novo<Tecla>F5</Tecla>
        </button>
      </header>
      {terminou && !!dados?.pastasSemAcesso && (
        <div className="alerta alerta-acesso">
          <Icone nome="alerta" />
          <span>
            <strong>
              O Windows não deixou ler {contar(dados.pastasSemAcesso, 'pasta', 'pastas')}.
            </strong>{' '}
            O total pode estar menor que o real.
          </span>
          <button
            className="botao medio"
            onClick={() => void api.reabrirComoAdministrador().catch(aoFalhar)}
          >
            Reabrir como administrador
          </button>
          <button
            className="botao-texto"
            onClick={() =>
              semAcesso
                ? setSemAcesso(null)
                : void api.pastasSemAcesso().then(setSemAcesso, aoFalhar)
            }
          >
            {semAcesso ? 'Esconder' : 'Ver pastas'}
          </button>
          {semAcesso && (
            <ul>
              {semAcesso.map((caminho) => (
                <li key={caminho}>
                  <code>{caminho}</code>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
      <div className="resumo">
        <div className="resumo-esquerda">
          <section className="cartao">
            <div className="cartao-titulo">
              <h2>{mapa && mapaBase !== 0 ? `Dentro de ${mapa.base.nome}` : 'Maiores pastas'}</h2>
              {mapaBase !== 0 ? (
                <button className="botao-texto fim" onClick={() => props.aoMudarBase(0)}>
                  Ver o mapa inteiro
                </button>
              ) : (
                <span className="rotulo fim">Clique para abrir no Explorador</span>
              )}
            </div>
            <MapaDeBlocos mapa={mapa} aoAbrir={props.aoAbrir} />
          </section>
          <div className="resumo-dupla">
            <section className="cartao">
              <div className="cartao-titulo">
                <h2>{porIdade ? 'Por idade' : 'Por tipo de arquivo'}</h2>
                <button className="botao-texto fim" onClick={() => setPorIdade(!porIdade)}>
                  {porIdade ? 'Ver por tipo' : 'Ver por idade'}
                </button>
              </div>
              <Rosca fatias={fatias} porIdade={porIdade} />
            </section>
            <section className="cartao">
              <h2>Maiores arquivos</h2>
              {dados?.maioresArquivos.map((arquivo) => (
                <button
                  key={arquivo.id}
                  className="arquivo-grande"
                  title={`${arquivo.pasta}\\${arquivo.nome}`}
                  onClick={() => props.aoAbrir(arquivo.pai, arquivo.id)}
                >
                  <Selo item={arquivo} />
                  <span>
                    <span className="cortar">{arquivo.nome}</span>
                    <span className="cortar rotulo">{encurtar(arquivo.pasta, props.sessao)}</span>
                  </span>
                  <strong>{tamanho(arquivo.tamanho)}</strong>
                </button>
              ))}
            </section>
          </div>
        </div>
        <section className="cartao limpar-agora">
          <h2>Dá para limpar agora</h2>
          <div className="destaque maior">{tamanho(paraLimpar)}</div>
          <p className="apoio">
            Só itens que programas recriam ou que você não abre há muito tempo.
          </p>
          {dados?.limpeza.map((grupo) => (
            <div key={grupo.tipo} className="grupo-lixo">
              <div>
                <span className="selo" style={{ width: 32, height: 32, color: 'var(--cor-lilas)' }}>
                  <Icone nome={LIXO[grupo.tipo].icone} tamanho={18} />
                </span>
                <span>
                  <strong>{LIXO[grupo.tipo].nome}</strong>
                  <span className="rotulo cortar">{explicar(grupo)}</span>
                </span>
                <button
                  className="botao medio"
                  aria-label={`Revisar ${LIXO[grupo.tipo].nome}`}
                  disabled={!terminou}
                  onClick={() => props.aoRevisarLixo(grupo.tipo)}
                >
                  Revisar
                </button>
              </div>
              <div>
                <Barra
                  parte={grupo.tamanho / dados.limpeza[0]!.tamanho}
                  cor="var(--cor-lilas)"
                />
                <strong>{tamanho(grupo.tamanho)}</strong>
              </div>
            </div>
          ))}
          <div className="espaco" />
          {dados && paraLimpar === 0 ? (
            <p className="rotulo">Nada para sugerir aqui.</p>
          ) : (
            <button
              className="botao principal alto"
              disabled={!terminou}
              onClick={() => props.aoRevisarLixo(null)}
            >
              {terminou ? `Revisar os ${tamanho(paraLimpar)}` : 'Espere o scan terminar'}
            </button>
          )}
        </section>
      </div>
    </main>
  )
}

const encurtar = (pasta: string, sessao: Sessao) =>
  pasta.slice(sessao.raiz.length).split('\\').filter(Boolean).join(' / ') || sessao.raiz

function explicar(grupo: GrupoDeLixo): string {
  switch (grupo.tipo) {
    case 'dependencias':
      return `${contar(grupo.itens, 'pasta', 'pastas')}, npm recria`
    case 'instaladorAntigo':
      return 'Downloads, há mais de 1 ano'
    case 'temporario':
      return 'Sem mudança há 7 dias'
    default:
      return `${contar(grupo.itens, 'pasta', 'pastas')}: ${grupo.exemplos.join(', ')}`
  }
}

function MapaDeBlocos(props: {
  mapa: Mapa | null
  aoAbrir: (pasta: number, item?: number | null) => void
}) {
  const area = useRef<HTMLDivElement>(null)
  const { largura, altura } = useTamanhoDe(area)
  const blocos = props.mapa?.blocos ?? []
  const outros = props.mapa?.outros ?? 0
  const valores = blocos.map((bloco) => bloco.tamanho)
  // "Outros" entra por último, mesmo se for maior: não é uma pasta que dá para abrir.
  const areas = dividirArea(outros > 0 ? [...valores, outros] : valores, largura + 4, altura + 4)
  let comuns = 0
  let doSistema = 0

  return (
    <div className="mapa" ref={area}>
      {areas.map((espaco, i) => {
        const bloco = blocos[i]
        // 4 px entre os blocos, como no mockup.
        const estilo = {
          padding: espaco.largura < 24 || espaco.altura < 24 ? 0 : undefined,
          left: espaco.x,
          top: espaco.y,
          width: Math.max(0, espaco.largura - 4),
          height: Math.max(0, espaco.altura - 4),
        }
        const comTexto = estilo.width >= 72 && estilo.height >= 44
        const apertado = estilo.width < 125 || estilo.height < 80
        const conteudo = (nome: string, bytes: number) =>
          comTexto && (
            <>
              <span className="cortar">{nome}</span>
              <small>{tamanho(bytes)}</small>
            </>
          )
        if (!bloco)
          return (
            <div
              key="outros"
              className="bloco"
              data-apertado={apertado}
              title={`Outros itens, ${tamanho(outros)}`}
              style={{ ...estilo, background: COR_DE_OUTROS }}
            >
              {conteudo('Outros', outros)}
            </div>
          )
        const cor = bloco.doSistema
          ? CORES_DO_SISTEMA[doSistema++ % CORES_DO_SISTEMA.length]
          : CORES_DO_MAPA[comuns++ % CORES_DO_MAPA.length]
        return (
          <button
            key={bloco.id}
            className="bloco"
            data-apertado={apertado}
            title={`${bloco.caminho}, ${tamanho(bloco.tamanho)}`}
            style={{ ...estilo, background: cor }}
            onClick={() =>
              bloco.pasta ? props.aoAbrir(bloco.id) : props.aoAbrir(bloco.pai, bloco.id)
            }
          >
            {conteudo(bloco.nome, bloco.tamanho)}
          </button>
        )
      })}
    </div>
  )
}

function Rosca({ fatias, porIdade }: { fatias: Fatia[]; porIdade: boolean }) {
  const total = fatias.reduce((soma, fatia) => soma + fatia.tamanho, 0)
  const cor = (fatia: Fatia, i: number) =>
    porIdade ? CORES_DAS_IDADES[i] : CORES_DOS_TIPOS[fatia.nome]
  let antes = 0
  return (
    <div className="rosca">
      <svg role="img" aria-label="Espaço por grupo" width="100" height="100" viewBox="0 0 42 42">
        {fatias.map((fatia, i) => {
          const parte = total ? (fatia.tamanho / total) * 100 : 0
          // Um respiro entre fatias, menos nas que sumiriam com ele.
          const visivel = parte > 1.4 ? parte - 0.8 : parte
          // 25 faz a primeira fatia começar no topo.
          const deslocamento = 25 - antes
          antes += parte
          return (
            <circle
              key={fatia.nome}
              cx="21"
              cy="21"
              r="15.915"
              fill="none"
              stroke={cor(fatia, i)}
              strokeWidth="6"
              strokeDasharray={`${visivel} ${100 - visivel}`}
              strokeDashoffset={deslocamento}
            />
          )
        })}
      </svg>
      <ul>
        {fatias.map((fatia, i) => (
          <li key={fatia.nome} title={contar(fatia.arquivos, 'arquivo', 'arquivos')}>
            <i style={{ background: cor(fatia, i) }} />
            <span>{fatia.nome}</span>
            <span>{tamanho(fatia.tamanho)}</span>
          </li>
        ))}
      </ul>
    </div>
  )
}
