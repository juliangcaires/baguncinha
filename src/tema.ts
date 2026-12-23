export type Tema = 'sistema' | 'escuro' | 'claro'

const sistemaClaro = matchMedia('(prefers-color-scheme: light)')

export const lerTema = () => (localStorage.getItem('tema') as Tema | null) ?? 'escuro'

export function aplicarTema(tema: Tema) {
  localStorage.setItem('tema', tema)
  const claro = tema === 'claro' || (tema === 'sistema' && sistemaClaro.matches)
  document.documentElement.dataset.tema = claro ? 'claro' : 'escuro'
}

sistemaClaro.addEventListener('change', () => aplicarTema(lerTema()))
