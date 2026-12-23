import type { Item } from './api'

const arquivos = import.meta.glob<string>('../design/icones/*.svg', {
  query: '?raw',
  import: 'default',
  eager: true,
})
const icones = Object.fromEntries(
  Object.entries(arquivos).map(([caminho, svg]) => [caminho.split('/').pop()!.slice(0, -4), svg]),
)

/** SVG da pasta design/icones. A cor vem do texto em volta. */
export function Icone({ nome, tamanho = 16 }: { nome: string; tamanho?: number }) {
  return (
    <span
      className="icone"
      aria-hidden="true"
      style={{ width: tamanho, height: tamanho }}
      dangerouslySetInnerHTML={{ __html: icones[nome] ?? '' }}
    />
  )
}

const POR_CATEGORIA: Record<string, [icone: string, cor: string]> = {
  'Jogos e apps': ['aplicativo', 'roxo-profundo'],
  Vídeo: ['video', 'roxo-profundo'],
  'Código e pacotes': ['codigo', 'orquidea'],
  'Imagem e 3D': ['imagem', 'roxo-profundo'],
  Sistema: ['aplicativo', 'texto-rotulo'],
  Compactados: ['compactado', 'orquidea'],
  Documentos: ['documento', 'roxo-profundo'],
}

const DADOS = ['db', 'sqlite', 'parquet', 'vhdx', 'vhd', 'mdf', 'ldf', 'bak', 'sst', 'dat', 'bin']

/** Ícone e cor de um item. A cor também pinta a barra de proporção da linha. */
export function aparencia(item: Item): { icone: string; cor: string } {
  const montar = (icone: string, cor: string) => ({ icone, cor: `var(--cor-${cor})` })
  if (item.protecao !== 'livre' && !item.liberado) return montar('protegido', 'texto-rotulo')
  if (item.lixo) {
    const icone = {
      dependencias: 'dependencias',
      cacheDeBuild: 'caches',
      saidaDeCompilacao: 'codigo',
      instaladorAntigo: 'aplicativo',
      temporario: 'temporarios',
    }[item.lixo.tipo]
    return montar(icone, 'lilas')
  }
  if (item.tipo === 'link') return montar('pasta', 'texto-rotulo')
  if (item.tipo === 'pasta') return montar('pasta', 'roxo-profundo')
  if (DADOS.includes(item.extensao)) return montar('dados', 'orquidea')
  const [icone, cor] = POR_CATEGORIA[item.categoria ?? ''] ?? ['documento', 'texto-apoio']
  return montar(icone, cor)
}

/** O quadradinho com o ícone. */
export function Selo({ item, tamanho = 28 }: { item: Item; tamanho?: number }) {
  const { icone, cor } = aparencia(item)
  return (
    <span className="selo" style={{ width: tamanho, height: tamanho, color: cor }}>
      <Icone nome={icone} tamanho={Math.round(tamanho * 0.57)} />
    </span>
  )
}
