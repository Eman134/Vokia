// Apoio dos E2E de aceite OR-9 (delegação pelo MCP) e OR-10 (réplicas): projeto de pasta simples, mapa com regra
// Liderança → Implementação, captura de eventos e leitura do log do CLI falso.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

export const STEP_TIMEOUT_MS = 60000
// Campos que a ferramenta delegate exige além de agent e task.
export const DELEGATE_BRIEF = { what: 'Executar o pedido', why: 'Cobrir o cenário do E2E', done: 'Resposta enviada', returns: 'Confirmação curta' }
const INTERPRETER_PREFIX = 'You extract a task definition'
const PROJECT_SYMBOL = 'folder'
const MOVEMENTS_TOOL = 'list_movements'
const MOVEMENTS_REPLY_MARK = `${MOVEMENTS_TOOL}: `
const ROLE_PREFIXES = ['You are ', 'Você é ']
const ACTIVE_MODEL = 'haiku'
const REVIEW_LAYER = 'revisao'
const RETURN_LIMIT = 2
const IMPLEMENT_LAYER = 'implementacao'

export const jsonLines = (path) => (existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : [])

// Fluxo do time: início → líder → implementadores → revisor → fim. O revisor só recebe dos implementadores, então o líder não o aciona direto.
function teamFlow(snapshot, implementers, execMode) {
  const leader = snapshot.settings.leaderAgent
  const reviewer = snapshot.placements.find((placement) => placement.layerId === REVIEW_LAYER)
  const syncMode = execMode === 'paralelo' ? 'assincrona' : 'sincrona'
  const edge = (fromNode, toNode, whenEvent, action, kind, mode = 'sincrona', turnLimit = null) => ({ fromNode, toNode, link: 'fluxo', syncMode: mode, whenEvent, isDefault: false, action, kind, turnLimit })
  return {
    nodes: snapshot.placements.map((placement) => ({ agentId: placement.agentId, layerId: placement.layerId, posX: placement.posX, posY: placement.posY })),
    gateways: [],
    edges: [
      edge('__inicio', leader, 'plano_aprovado', 'delegar', 'planejar'),
      ...implementers.map((placement) => edge(leader, placement.agentId, 'tarefa_concluida', 'delegar', 'implementar', syncMode, RETURN_LIMIT)),
      ...implementers.map((placement) => edge(placement.agentId, reviewer.agentId, 'tarefa_concluida', 'delegar', 'revisar')),
      edge(reviewer.agentId, '__fim', 'revisao_aprovou', 'escalar', 'revisar'),
    ],
    start: null,
    end: null,
  }
}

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
    await ok('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
    const snapshot = await ok('get_orchestration', { projectId })
    await ok('save_orchestration_settings', { projectId, settings: { ...snapshot.settings, enforcement: 'on', humanGate: 'nunca', maxParallel: 4 } })
    const placed = snapshot.placements.filter((placement) => placement.layerId === IMPLEMENT_LAYER)
    await ok('save_team_flow', { teamId: snapshot.teams[0].id, draft: teamFlow(snapshot, placed, execMode) })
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

  // O papel no prompt do agente segue o idioma do app ("You are X," ou "Você é X,").
  const isAgent = (call, name) => ROLE_PREFIXES.some((prefix) => call.role.includes(`${prefix}${name},`))

  // list_movements só existe como tool MCP: o líder a chama pelo CLI falso e o JSON volta na resposta dele.
  async function movements(projectId, leader) {
    await sendAndWait(projectId, leader, `ferramenta ${MOVEMENTS_TOOL} {}`)
    const reply = agentCalls().findLast((call) => call.reply?.includes(MOVEMENTS_REPLY_MARK))?.reply
    if (reply === undefined) throw new Error('o líder não devolveu o resultado de list_movements')
    return JSON.parse(reply.slice(reply.indexOf(MOVEMENTS_REPLY_MARK) + MOVEMENTS_REPLY_MARK.length))
  }

  return { ok, agentCalls, isAgent, movements, events, installEventCapture, prepareFake, setupMap, sendAndWait }
}
