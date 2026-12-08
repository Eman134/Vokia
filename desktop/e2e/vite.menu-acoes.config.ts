import { fileURLToPath } from 'node:url'
import { defineConfig, mergeConfig } from 'vite'
import telas from './vite.telas.config'

// Build de teste: além dos mocks do vite.telas.config.ts, troca railNav.ts por um stub com ACTIVE_PAGE = 'mapa'.
// A produção (src/shell/railNav.ts) não muda.
const railNavStub = fileURLToPath(new URL('./menu-acoes-mapa/railNav.ts', import.meta.url))

export default mergeConfig(
  telas,
  defineConfig({
    resolve: {
      alias: [{ find: /^(\.\.\/)+shell\/railNav$/, replacement: railNavStub }],
    },
  }),
)
