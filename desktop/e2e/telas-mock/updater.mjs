// Substitui @tauri-apps/plugin-updater só no build de teste: download e install não baixam nada.
const UPDATE_METADATA = {
  version: '1.1.0',
  currentVersion: '1.0.0',
  date: '2026-10-01T00:00:00Z',
  body: 'Correções da barra.',
}

window.__IPC_LOG__ ??= []

class Update {
  constructor(metadata) {
    Object.assign(this, metadata)
  }

  async download() {
    window.__IPC_LOG__.push({ cmd: 'plugin:updater|download' })
  }

  async install() {
    window.__IPC_LOG__.push({ cmd: 'plugin:updater|install' })
  }

  async close() {}
}

export async function check() {
  window.__IPC_LOG__.push({ cmd: 'plugin:updater|check' })
  let offered = 'no'
  try {
    offered = sessionStorage.getItem('__update') ?? 'no'
  } catch {
    offered = 'no'
  }
  return offered === 'yes' ? new Update(UPDATE_METADATA) : null
}
