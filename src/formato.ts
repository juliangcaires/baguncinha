const UNIDADES = ['B', 'KB', 'MB', 'GB', 'TB']

/** Base 1024, como o Explorer do Windows: `21,4 GB`. */
export function tamanho(bytes: number, casas = 1): string {
  let valor = bytes
  let unidade = 0
  // 1023,95 já arredonda para 1024,0, então troca de unidade antes.
  while (valor >= 1023.95 && unidade < UNIDADES.length - 1) {
    valor /= 1024
    unidade++
  }
  const decimais = unidade === 0 ? 0 : casas
  const texto = valor.toLocaleString('pt-BR', {
    minimumFractionDigits: decimais,
    maximumFractionDigits: decimais,
  })
  return `${texto} ${UNIDADES[unidade]}`
}

export const numero = (valor: number) => valor.toLocaleString('pt-BR')

export const contar = (valor: number, um: string, varios: string) =>
  `${numero(valor)} ${valor === 1 ? um : varios}`

export function porcento(parte: number, casas = 0): string {
  const valor = parte * 100
  if (valor > 0 && valor < 1 && casas === 0) return '<1%'
  return `${valor.toLocaleString('pt-BR', { maximumFractionDigits: casas })}%`
}

/** `há 7 meses`. As datas vêm do Rust em segundos. */
export function haQuanto(segundos: number, agora = Date.now() / 1000): string {
  const minutos = Math.floor((agora - segundos) / 60)
  const dias = Math.floor(minutos / 1440)
  if (segundos <= 0) return 'sem data'
  if (minutos < 1) return 'agora'
  if (minutos < 60) return `há ${minutos} min`
  if (dias < 1) return `há ${Math.floor(minutos / 60)} h`
  if (dias === 1) return 'ontem'
  if (dias < 30) return `há ${dias} dias`
  if (dias < 365) return `há ${contar(Math.floor(dias / 30), 'mês', 'meses')}`
  return `há ${contar(Math.floor(dias / 365), 'ano', 'anos')}`
}

/** `abril de 2026` */
export const mesEAno = (segundos: number) =>
  new Date(segundos * 1000).toLocaleDateString('pt-BR', { month: 'long', year: 'numeric' })

export function duracao(segundos: number): string {
  if (segundos < 1) return 'menos de 1 segundo'
  if (segundos < 60) return contar(Math.round(segundos), 'segundo', 'segundos')
  return `${Math.round(segundos / 60)} min`
}

/** Divide o nome para o corte ficar no meio, com a extensão sempre à vista. */
export function partirNome(nome: string): [string, string] {
  if (nome.length <= 20) return [nome, '']
  // Array.from não separa um emoji ao meio.
  const letras = Array.from(nome)
  return [letras.slice(0, -11).join(''), letras.slice(-11).join('')]
}
