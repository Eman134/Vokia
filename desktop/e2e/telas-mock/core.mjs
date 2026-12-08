// Substitui @tauri-apps/api/core só no build de teste (vite.telas.config.ts). O backend Rust não roda no navegador.
import { TEAM_LISTING } from '../time-fixture.mjs'

window.__IPC_LOG__ ??= []
window.__releaseCli = () => releaseCli?.()

const CLI_PROBLEM = {
  reason: 'Não encontrei o comando claude no PATH.',
  fixCommand: 'npm install -g @anthropic-ai/claude-code',
}

// Com projeto selecionado o trilho libera as páginas que exigem projeto (Memória, Skills).
const PROJECT = { id: 1, name: 'loja-online', path: 'C:/loja-online', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }

let releaseCli = null

function session(key, fallback) {
  try {
    return sessionStorage.getItem(key) ?? fallback
  } catch {
    return fallback
  }
}

function cliResponse() {
  const mode = session('__cli_mode', 'ok')
  if (mode === 'missing') return Promise.resolve(CLI_PROBLEM)
  if (mode === 'reject') return Promise.reject(new Error('verificação indisponível'))
  if (mode === 'deferred') return new Promise((resolve) => (releaseCli = () => resolve(null)))
  return Promise.resolve(null)
}

export function invoke(cmd, args) {
  window.__IPC_LOG__.push({ cmd, args })
  if (cmd === 'cli_problem') return cliResponse()
  if (cmd === 'check_connection') return Promise.resolve(true)
  if (cmd === 'get_settings') return Promise.resolve({})
  if (cmd === 'list_projects') return Promise.resolve([PROJECT])
  if (cmd === 'list_agents') return Promise.resolve(TEAM_LISTING)
  if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
  return Promise.resolve(null)
}
