// Apoio dos E2E de aceite OR-9 (delegação pelo MCP) e OR-10 (réplicas): projeto de pasta simples, mapa com regra
// Liderança → Implementação, captura de eventos e leitura do log do CLI falso.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

export const STEP_TIMEOUT_MS = 60000
const INTERPRETER_PREFIX = 'Você extrai a definição de uma tarefa'
const PROJECT_SYMBOL = 'folder'
const LEADER_LAYER = 'lideranca'
const IMPLEMENT_LAYER = 'implementacao'

export const jsonLines = (path) => (existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : [])

export function createApoio({ cdp, fakeDir, folderName }) {
  const { evaluate, invoke } = cdp
  const logFile = join(fakeDir ?? '', 'fake-log.jsonl')
  const configFile = join(fakeDir ?? '', 'fake-config.json')

  const ok = async (command, args) => {
    const result = await invoke(command, args)
    if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
    return result.ok
  }
  const agentCalls = () => jsonLines(logFile).filter((entry) => entry.pid !== undefined && !entry.role.startsWith(INTERPRETER_PREFIX))
  const events = () => evaluate('window.__ev.slice()')

  async function installEventCapture() {
    await evaluate(`(() => {
      window.__ev = []
      const handler = window.__TAURI_INTERNALS__.transformCallback((event) => window.__ev.push(event.payload))
      return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: 'vokia://event', target: { kind: 'Any' }, handler })
    })()`)
  }

  function prepareFake() {
    mkdirSync(fakeDir, { recursive: true })
    rmSync(logFile, { force: true })
    writeFileSync(configFile, JSON.stringify({}))
  }

  // Projeto com pasta simples (sem git) e mapa ligado: Liderança → Implementação com o modo de execução pedido.
  async function setupMap({ execMode, maxInstances }) {
    const folder = join(tmpdir(), folderName)
    mkdirSync(folder, { recursive: true })
    const created = await ok('create_project', { input: { name: folderName, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
    const projectId = created.id
    await ok('select_project', { id: projectId })
    const snapshot = await ok('get_orchestration', { projectId })
    await ok('save_orchestration_settings', { projectId, settings: { ...snapshot.settings, enforcement: 'on', humanGate: 'nunca', maxParallel: 4 } })
    await ok('save_rule', { projectId, draft: { id: null, fromLayer: LEADER_LAYER, toLayer: IMPLEMENT_LAYER, whenEvent: 'tarefa_concluida', action: 'delegar', kind: 'implementar', execMode, returnLimit: 2 } })
    const placed = snapshot.placements.filter((placement) => placement.layerId === IMPLEMENT_LAYER)
    for (const placement of placed) {
      await ok('place_agent', { projectId, draft: { agentId: placement.agentId, teamId: placement.teamId, layerId: placement.layerId, instructions: placement.instructions, maxInstances } })
    }
    const agents = (await ok('list_agents')).agents
    const nameOf = (id) => agents.find((agent) => agent.id === id)?.name
    return { projectId, snapshot, nameOf, leader: snapshot.settings.leaderAgent, implementers: placed.map((placement) => placement.agentId), reviewer: snapshot.placements.find((placement) => placement.layerId === 'revisao')?.agentId }
  }

  async function sendAndWait(projectId, agent, text) {
    const from = (await events()).length
    const sent = await invoke('send_request', { text, to: agent, projectId, runId: null, itemId: null })
    if (sent.err !== undefined) throw new Error(`send_request falhou: ${JSON.stringify(sent.err)}`)
    const idle = await waitUntil(async () => ((await evaluate(`Object.values(${STORE('team')}.states).every((state) => state === 'idle')`)) ? true : null), STEP_TIMEOUT_MS)
    return { from, idle: idle === true }
  }

  return { ok, agentCalls, events, installEventCapture, prepareFake, setupMap, sendAndWait }
}
