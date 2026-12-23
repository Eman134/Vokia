// Dados do E2E da navegação: dois projetos (um com git e duas branches), cards, canais, conversa sem card e mensagens de agentes.
import { spawnSync } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createGitRepo } from './projeto-git-comum.mjs'

const VOKIA_EVENT = 'vokia://event'
const DB_FILE = 'vokia.db'
const PROJECT_ICON = 'folder'
const PERMISSION_LIFETIME_MS = 10 * 60 * 1000
export const EXTRA_BRANCH = 'feature/menu'

export const createSeed = ({ invoke, evaluate, dataDir }) => {
  let sequence = 0

  async function ok(command, args) {
    const result = await invoke(command, args)
    if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
    return result.ok
  }

  const emit = (payload) =>
    evaluate(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', ${JSON.stringify({ event: VOKIA_EVENT, payload })}).then(() => null)`)

  const createProject = (name, folder) =>
    ok('create_project', { input: { name, symbol: PROJECT_ICON, description: '', origin: { kind: 'folder', path: folder } } })

  function gitFolder() {
    const folder = createGitRepo('vokia-e2e-sidebar-', { 'app.txt': 'um\ndois\n' }, { 'app.txt': 'um\ntrês\nquatro\n', 'novo.txt': 'novo\n' })
    const branch = spawnSync('git', ['branch', EXTRA_BRANCH], { cwd: folder, encoding: 'utf8' })
    if (branch.status !== 0) throw new Error(`git branch falhou: ${branch.stderr}`)
    return folder
  }

  const plainFolder = () => mkdtempSync(join(tmpdir(), 'vokia-e2e-sidebar-b-'))

  async function createCard(projectId, title, column) {
    const card = await ok('create_backlog_item', { projectId, request: { title, description: '', origin: 'usuario' }, workspace: null })
    if (column !== 'Backlog') await ok('move_backlog_item', { projectId, id: card.id, column })
    return card.id
  }

  // Mensagem de agente gravada como o orquestrador grava e anunciada pelo mesmo evento.
  async function agentMessage({ projectId, from, text, channelId = null, itemId = null }) {
    const time = Date.now()
    const db = new DatabaseSync(join(dataDir, DB_FILE))
    try {
      db.exec('PRAGMA busy_timeout = 5000')
      db.prepare('INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, channel_id, item_id) VALUES (?, ?, ?, ?, ?, ?, ?)').run(
        projectId, from, 'user', text, time, channelId, itemId,
      )
    } finally {
      db.close()
    }
    await emit({ type: 'message', from, to: 'user', text, time, projectId, ...(channelId !== null && { channelId }), ...(itemId !== null && { itemId }) })
  }

  async function askPermission({ projectId, agent, detail, channelId, itemId }) {
    sequence += 1
    const id = `e2e-permissao-${sequence}`
    await emit({
      type: 'permission', id, agent, tool: 'Bash', detail, projectId, expiresAt: Date.now() + PERMISSION_LIFETIME_MS, approvedBefore: 0, suggestAlways: false,
      ...(channelId !== undefined && { channelId }), ...(itemId !== undefined && { itemId }),
    })
    return id
  }

  const closePermission = (id, projectId) => emit({ type: 'permission-closed', id, projectId, outcome: 'denied' })
  const agentState = (projectId, agent, state, origin = {}) => emit({ type: 'agent-state', agent, state, projectId, ...origin })
  const unread = () => ok('list_unread', { args: {} })

  return { ok, emit, createProject, gitFolder, plainFolder, createCard, agentMessage, askPermission, closePermission, agentState, unread }
}
