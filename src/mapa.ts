export interface Retangulo {
  x: number
  y: number
  largura: number
  altura: number
}

/**
 * Treemap "squarified": enche a área em faixas, sempre no lado menor, e fecha a faixa
 * quando o próximo bloco deixaria os retângulos mais finos.
 * Espera os valores do maior para o menor.
 */
export function dividirArea(valores: number[], largura: number, altura: number): Retangulo[] {
  const total = valores.reduce((soma, valor) => soma + valor, 0)
  if (total <= 0 || largura <= 0 || altura <= 0) return []
  const areas = valores.map((valor) => (valor / total) * largura * altura)
  const saida: Retangulo[] = []
  let livre: Retangulo = { x: 0, y: 0, largura, altura }
  let inicio = 0

  while (inicio < areas.length) {
    const lado = Math.min(livre.largura, livre.altura)
    let fim = inicio + 1
    let soma = areas[inicio]!
    while (fim < areas.length) {
      const novaSoma = soma + areas[fim]!
      const antes = piorProporcao(areas.slice(inicio, fim), soma, lado)
      const depois = piorProporcao(areas.slice(inicio, fim + 1), novaSoma, lado)
      if (depois > antes) break
      soma = novaSoma
      fim++
    }

    const espessura = soma / lado
    const deitado = livre.largura >= livre.altura
    let posicao = 0
    for (const area of areas.slice(inicio, fim)) {
      const comprimento = area / espessura
      saida.push(
        deitado
          ? { x: livre.x, y: livre.y + posicao, largura: espessura, altura: comprimento }
          : { x: livre.x + posicao, y: livre.y, largura: comprimento, altura: espessura },
      )
      posicao += comprimento
    }
    livre = deitado
      ? { ...livre, x: livre.x + espessura, largura: livre.largura - espessura }
      : { ...livre, y: livre.y + espessura, altura: livre.altura - espessura }
    inicio = fim
  }
  return saida
}

/** 1 é um quadrado; quanto maior, mais fino. */
function piorProporcao(areas: number[], soma: number, lado: number): number {
  const espessura = soma / lado
  return Math.max(
    ...areas.map((area) => {
      const comprimento = area / espessura
      return Math.max(comprimento / espessura, espessura / comprimento)
    }),
  )
}
