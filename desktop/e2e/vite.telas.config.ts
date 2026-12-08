import { fileURLToPath } from 'node:url'
import { defineConfig, mergeConfig } from 'vite'
import base from '../vite.config'

// Build de teste: troca só os módulos @tauri-apps/* por mocks. A produção (vite.config.ts) não muda.
const mock = (name: string) => fileURLToPath(new URL(`./telas-mock/${name}`, import.meta.url))

export default mergeConfig(
  base,
  defineConfig({
    resolve: {
      alias: [
        { find: /^@tauri-apps\/api\/core$/, replacement: mock('core.mjs') },
        { find: /^@tauri-apps\/api\/event$/, replacement: mock('event.mjs') },
        { find: /^@tauri-apps\/plugin-updater$/, replacement: mock('updater.mjs') },
        { find: /^@tauri-apps\/plugin-process$/, replacement: mock('process.mjs') },
      ],
    },
  }),
)
