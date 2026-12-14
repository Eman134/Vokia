// Substitui @tauri-apps/api/core só no build de teste (vite.telas.config.ts). O backend Rust não roda no navegador.
import { TEAM_LISTING } from '../time-fixture.mjs'

window.__IPC_LOG__ ??= []

// Com projeto selecionado o trilho libera as páginas que exigem projeto (Memória, Skills).
const PROJECT = { id: 1, name: 'loja-online', path: 'C:/loja-online', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }

export function invoke(cmd, args) {
  window.__IPC_LOG__.push({ cmd, args })
  if (cmd === 'check_connection') return Promise.resolve(true)
  if (cmd === 'get_settings') return Promise.resolve({})
  if (cmd === 'list_projects') return Promise.resolve([PROJECT])
  if (cmd === 'list_agents') return Promise.resolve(TEAM_LISTING)
  if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
  return Promise.resolve(null)
}
