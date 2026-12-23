import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import pacote from './package.json' with { type: 'json' }

export default defineConfig({
  plugins: [react()],
  define: { __VERSAO__: JSON.stringify(pacote.version) },
  server: { port: 5174, strictPort: true, watch: { ignored: ['**/target/**', '**/src-tauri/**'] } },
  clearScreen: false,
})
