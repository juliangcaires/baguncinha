import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '../design/fontes/fontes.css'
import '../design/tokens/tokens.css'
import './estilos.css'
import { App } from './App'
import { aplicarTema, lerTema } from './tema'

aplicarTema(lerTema())

createRoot(document.getElementById('raiz')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
