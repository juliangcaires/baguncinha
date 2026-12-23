import { describe, expect, test } from 'vitest'
import { haQuanto, partirNome, porcento, tamanho } from './formato'
import { dividirArea } from './mapa'

describe('formato', () => {
  test('tamanho em base 1024, com vírgula', () => {
    expect(tamanho(0)).toBe('0 B')
    expect(tamanho(1536)).toBe('1,5 KB')
    expect(tamanho(21.4 * 1024 ** 3)).toBe('21,4 GB')
    expect(tamanho(1024 ** 3 - 1)).toBe('1,0 GB')
    expect(tamanho(931 * 1024 ** 3, 0)).toBe('931 GB')
  })
  test('datas relativas', () => {
    const agora = 1_800_000_000
    const dia = 86400
    expect(haQuanto(agora - 30, agora)).toBe('agora')
    expect(haQuanto(agora - dia, agora)).toBe('ontem')
    expect(haQuanto(agora - 40 * dia, agora)).toBe('há 1 mês')
    expect(haQuanto(agora - 800 * dia, agora)).toBe('há 2 anos')
    expect(haQuanto(0, agora)).toBe('sem data')
  })
  test('porcentagem pequena não vira zero', () => {
    expect(porcento(0.001)).toBe('<1%')
    expect(porcento(0)).toBe('0%')
    expect(porcento(0.027, 1)).toBe('2,7%')
  })
  test('nome longo mantém a extensão', () => {
    const [inicio, fim] = partirNome('dataset-precos-historico-nacional-v3.parquet')
    expect(fim).toBe('-v3.parquet')
    expect(inicio + fim).toBe('dataset-precos-historico-nacional-v3.parquet')
  })
})

test('mapa preenche a área inteira, em proporção', () => {
  const valores = [50, 30, 10, 6, 4]
  const blocos = dividirArea(valores, 600, 300)
  expect(blocos).toHaveLength(5)
  blocos.forEach((bloco, i) => {
    expect(bloco.largura * bloco.altura).toBeCloseTo((valores[i]! / 100) * 180_000)
    expect(bloco.x + bloco.largura).toBeLessThanOrEqual(600.001)
    expect(bloco.y + bloco.altura).toBeLessThanOrEqual(300.001)
  })
  expect(dividirArea([], 600, 300)).toEqual([])
  expect(dividirArea([0], 600, 300)).toEqual([])
})
