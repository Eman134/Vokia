import { fileURLToPath } from 'node:url'
import { defineConfig, mergeConfig } from 'vite'
import telas from './vite.telas.config'

// Build de teste: mocks de @tauri-apps (telas) e stub de railNav.ts que restaura ACTIVE_PAGE. A produção não muda.
const railNavStub = fileURLToPath(new URL('./balao-stub/railNav.ts', import.meta.url))

export default mergeConfig(
  telas,
  defineConfig({
    resolve: {
      alias: [{ find: /^(\.\.\/)+shell\/railNav$/, replacement: railNavStub }],
    },
  }),
)
