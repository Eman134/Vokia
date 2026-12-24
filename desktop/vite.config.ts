import { defineConfig, loadEnv } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'

const { E2E_FROZEN_UI } = loadEnv('', '.', 'E2E_')

// Porta fixa: precisa bater com build.devUrl em src-tauri/tauri.conf.json.
export default defineConfig({
  plugins: [vue(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // No E2E, um arquivo salvo por outra pessoa recarregaria o app no meio do roteiro.
    watch: E2E_FROZEN_UI ? null : { ignored: ['**/src-tauri/**'] },
  },
})
