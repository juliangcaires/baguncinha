// Tudo que a interface pede ao Rust passa por aqui. Os tipos espelham as structs de src-tauri.
import { invoke } from '@tauri-apps/api/core'

export type TipoLixo =
  | 'dependencias'
  | 'cacheDeBuild'
  | 'saidaDeCompilacao'
  | 'instaladorAntigo'
  | 'temporario'

export interface Item {
  id: number
  nome: string
  tipo: 'pasta' | 'arquivo' | 'link'
  categoria: string | null
  extensao: string
  tamanho: number
  modificado: number
  lixo: { tipo: TipoLixo; rotulo: string; comoVolta: string } | null
  protecao: 'livre' | 'protegido' | 'bloqueado'
  liberado: boolean
  marca: 'nenhuma' | 'direta' | 'herdada'
}

export interface Linha extends Item {
  nivel: number
  parte: number
  temFilhos: boolean
  pasta: string
}

export interface Passo {
  id: number
  nome: string
}

export interface Pedaco extends Passo {
  tamanho: number
}

export interface ListaAberta {
  linhas: number
  cortada: boolean
  trilha: Passo[]
  caminho: string
  tamanho: number
  arquivos: number
  itens: number
  semAcesso: boolean
}

export type Campo = 'tamanho' | 'nome' | 'modificado'

export interface Consulta {
  pasta: number
  expandidas: number[]
  campo: Campo
  crescente: boolean
  busca: string
}

export interface Detalhes extends Item {
  caminho: string
  pasta: string
  parteDaPasta: number
  arquivos: number
  pastas: number
  semAcesso: boolean
  motivoDaProtecao: string
  maiores: Pedaco[]
}

export interface Fatia {
  nome: string
  tamanho: number
  arquivos: number
}

export interface GrupoDeLixo {
  tipo: TipoLixo
  itens: number
  tamanho: number
  exemplos: string[]
}

export interface Resumo {
  tamanho: number
  arquivos: number
  tipos: Fatia[]
  idades: Fatia[]
  maioresArquivos: (Item & { pasta: string; pai: number })[]
  limpeza: GrupoDeLixo[]
  pastasSemAcesso: number
}

export interface Bloco extends Pedaco {
  pai: number
  caminho: string
  pasta: boolean
  doSistema: boolean
}

export interface Mapa {
  base: Passo
  tamanho: number
  blocos: Bloco[]
  outros: number
}

export interface Disco {
  /** `C:\` */
  raiz: string
  nome: string
  total: number
  livre: number
}

export interface Progresso {
  sessao: number
  situacao: 'escaneando' | 'pausado' | 'concluido' | 'cancelado'
  arquivos: number
  pastas: number
  tamanho: number
  pastaAtual: string
}

export interface ProgressoDuplicados {
  sessao: number
  feito: number
  total: number
  terminou: boolean
}

export type Copia = Item & { pasta: string; criado: number }

export interface Grupo {
  indice: number
  tamanho: number
  copias: Copia[]
}

export interface Duplicados {
  grupos: Grupo[]
  total: number
  desperdicio: number
}

export interface Total {
  itens: number
  arquivos: number
  tamanho: number
}

export interface DiscoNaRevisao {
  raiz: string
  total: number
  livre: number
  lixeiraUsada: number
  lixeiraLimite: number
}

export interface Revisao {
  itens: (Item & { pasta: string; motivo: string; naoCabe: boolean })[]
  total: Total
  disco: DiscoNaRevisao | null
  impedimentos: string[]
  avisos: string[]
}

export interface Falha {
  caminho: string
  motivo: string
}

export interface Resultado {
  itens: number
  tamanho: number
  segundos: number
  falhas: Falha[]
  disco: DiscoNaRevisao | null
}

export interface Desfeito {
  itens: number
  falhas: Falha[]
  escanearDeNovo: boolean
}

export type GrupoDoRelatorio =
  | 'jogos'
  | 'programas'
  | 'windows'
  | 'projetos'
  | 'recriavel'
  | 'discosVirtuais'
  | 'midia'
  | 'documentos'
  | 'lixeira'
  | 'outros'

export interface Instalado {
  id: number
  /** `null` num jogo sem desinstalador. */
  chave: string | null
  nome: string
  tamanho: number
  ultimoUso: number | null
  nuncaAberto: boolean
}

interface Conjunto {
  ids: number[]
  tamanho: number
}

export type Exemplo = Item & { pai: number; pasta: string }
type NomeDoConjunto =
  | 'maiores'
  | 'instaladores'
  | 'instaladoresDeJogos'
  | 'downloadsParados'
  | 'recriavel'
  | 'esquecidos'
  | 'discosVirtuais'

export interface Relatorio extends Record<NomeDoConjunto, Conjunto> {
  tamanho: number
  arquivos: number
  partes: { grupo: GrupoDoRelatorio; tamanho: number }[]
  jogos: Instalado[]
  programas: Instalado[]
  hibernacao: number
  naLixeira: number
  exemplos: Record<NomeDoConjunto, Exemplo[]>
}

export const api = {
  pastaInicial: () => invoke<string | null>('pasta_inicial'),
  discos: () => invoke<Disco[]>('discos'),
  escolherPasta: () => invoke<string | null>('escolher_pasta'),
  iniciarScan: (caminho: string) =>
    invoke<{ sessao: number; raiz: string }>('iniciar_scan', { caminho }),
  pausarScan: (pausado: boolean) => invoke('pausar_scan', { pausado }),
  cancelarScan: () => invoke('cancelar_scan'),

  abrirLista: (consulta: Consulta) => invoke<ListaAberta>('abrir_lista', { consulta }),
  lerLinhas: (inicio: number, quantidade: number) =>
    invoke<Linha[]>('ler_linhas', { inicio, quantidade }),
  posicaoNaLista: (id: number) => invoke<number | null>('posicao_na_lista', { id }),
  detalhes: (id: number) => invoke<Detalhes>('detalhes', { id }),
  resumo: () => invoke<Resumo>('resumo'),
  relatorio: () => invoke<Relatorio>('relatorio'),
  desinstalar: (chave: string) => invoke('desinstalar', { chave }),
  mapa: (base: number) => invoke<Mapa>('mapa', { base }),
  pastasSemAcesso: () => invoke<string[]>('pastas_sem_acesso'),

  procurarDuplicados: () => invoke('procurar_duplicados'),
  cancelarDuplicados: () => invoke('cancelar_duplicados'),
  gruposDuplicados: () => invoke<Duplicados | null>('grupos_duplicados'),

  marcar: (ids: number[], marcado: boolean) => invoke<Total>('marcar', { ids, marcado }),
  marcarIntervalo: (de: number, ate: number) => invoke<Total>('marcar_intervalo', { de, ate }),
  marcarTudo: () => invoke<Total>('marcar_tudo'),
  desmarcarTudo: () => invoke<Total>('desmarcar_tudo'),
  marcarLixo: (tipo: TipoLixo | null) => invoke<Total>('marcar_lixo', { tipo }),
  marcarCopias: (grupo: number, manter: number) =>
    invoke<Total>('marcar_copias', { grupo, manter }),
  manterMaisAntigas: () => invoke<Total>('manter_mais_antigas'),
  liberarProtegido: (id: number, digitado: string) =>
    invoke<Total>('liberar_protegido', { id, digitado }),

  revisar: () => invoke<Revisao>('revisar'),
  versionados: () => invoke<{ itens: number[]; falhou: boolean }>('versionados'),
  limpar: (total: Total) =>
    invoke<Resultado>('limpar', { itens: total.itens, tamanho: total.tamanho }),
  desfazer: () => invoke<Desfeito>('desfazer'),

  abrirPasta: (id: number) => invoke('abrir_pasta', { id }),
  reproduzir: (id: number) => invoke('reproduzir', { id }),
  abrirLixeira: () => invoke('abrir_lixeira'),
  abrirLimpezaDeDisco: () => invoke('abrir_limpeza_de_disco'),
  reabrirComoAdministrador: () => invoke('reabrir_como_administrador'),
}
