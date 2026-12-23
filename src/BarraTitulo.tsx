import { getCurrentWindow } from '@tauri-apps/api/window'

export function Logo({ tamanho = 18 }: { tamanho?: number }) {
  return (
    <svg width={tamanho} height={tamanho} viewBox="0 0 18 18" aria-hidden="true">
      <rect x="1" y="1" width="9" height="16" rx="2.5" fill="#9B6BFF" />
      <rect x="12" y="1" width="5" height="9" rx="2" fill="#CBAAFF" />
      <rect x="12" y="12" width="5" height="5" rx="2" fill="#7F55F7" />
    </svg>
  )
}

export function BarraTitulo({ aoAbrirSobre }: { aoAbrirSobre: () => void }) {
  const janela = getCurrentWindow()
  return (
    <div className="barra-titulo" data-tauri-drag-region>
      <button className="marca" onClick={aoAbrirSobre} title="Sobre o Baguncinha">
        <Logo />
        Baguncinha
        <span className="versao">{__VERSAO__}</span>
      </button>
      <div className="arrastar" data-tauri-drag-region />
      <button aria-label="Minimizar" onClick={() => void janela.minimize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" stroke="currentColor">
          <path d="M0 5h10" />
        </svg>
      </button>
      <button aria-label="Maximizar" onClick={() => void janela.toggleMaximize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor">
          <rect x=".5" y=".5" width="9" height="9" rx="1.5" />
        </svg>
      </button>
      <button className="fechar" aria-label="Fechar" onClick={() => void janela.close()}>
        <svg width="10" height="10" viewBox="0 0 10 10" stroke="currentColor">
          <path d="M0 0l10 10M10 0L0 10" />
        </svg>
      </button>
    </div>
  )
}
