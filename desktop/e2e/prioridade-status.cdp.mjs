// E2E da prioridade do status do time (Etapa 15, forma (f) da seção 6): com decisão pendente e agente trabalhando,
// a barra mostra "Precisa de você"; erro vence decisão pendente; sem decisão volta a "trabalhando".
// Front com IPC do Tauri stubado (dependência externa). Uso, com o Vite em :1420 e um Edge com CDP em :9222:
//   node e2e/prioridade-status.cdp.mjs
import { TEAM_AGENTS, TEAM_LISTING_JS } from './time-fixture.mjs'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const CDP_PORT = Number(process.env.PRIORIDADE_CDP_PORT ?? 9222)
const APP_URL = process.env.PRIORIDADE_APP_URL ?? 'http://localhost:1420/'
const VOKIA_EVENT = 'vokia://event'
const SETTLE_MS = 400
const RENDER_MS = 300
const READY_TIMEOUT_MS = 8000
const PROJECT_ID = 1
const WORKING_TEXT = 'Ember trabalhando · um agente'
const NEEDS_YOU_TEXT = 'Precisa de você'
const ERROR_TEXT = 'Algo quebrou · o último pedido falhou'
const DECISION_ID = 901
const PILL_JS = `document.querySelector('form:has(input[role="combobox"])')`
const STATUS_JS = `(() => { const pill = ${PILL_JS}; return pill?.querySelector('span.flex-col > span.font-semibold')?.textContent.trim() ?? null })()`

const IPC_STUB = `(() => {
  const listeners = []
  const callbacks = {}
  let nextId = 1
  window.__TAURI_INTERNALS__ = {
    transformCallback(callback) { const id = nextId++; callbacks[id] = callback; return id },
    unregisterCallback() {},
    invoke(cmd, args) {
      if (cmd === 'cli_problem') return Promise.resolve(null)
      if (cmd === 'list_agents') return Promise.resolve(${TEAM_LISTING_JS})
      if (cmd === 'check_connection') return Promise.resolve(true)
      if (cmd === 'get_settings') return Promise.resolve({})
      if (cmd === 'list_projects') return Promise.resolve([{ id: ${PROJECT_ID}, name: 'prioridade-e2e', path: 'C:/prioridade-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }])
      if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
      if (cmd === 'plugin:event|listen') { listeners.push({ event: args.event, handler: args.handler }); return Promise.resolve(nextId++) }
      return Promise.resolve(null)
    },
  }
  window.__emitVokiaEvent = (payload) => {
    for (const listener of listeners) {
      if (listener.event === '${VOKIA_EVENT}') callbacks[listener.handler]({ event: listener.event, id: 0, payload })
    }
  }
})()`

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: 'http://localhost:1420' })
const { evaluate, send } = cdp
const results = []

function check(name, passed, detail = '') {
  results.push(passed)
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}

async function openFresh() {
  const navigation = await send('Page.navigate', { url: APP_URL })
  if (navigation.errorText) throw new Error(`falha ao abrir ${APP_URL}: ${navigation.errorText}`)
  await cdp.waitForAppMount()
  const ready = await waitUntil(() => evaluate(`!!${PILL_JS}`), READY_TIMEOUT_MS)
  if (!ready) throw new Error('a barra de ação não apareceu')
  await sleep(SETTLE_MS)
}

// Emite pelo mesmo handler que o `listen()` do app usa: o stub guarda o callback de cada escuta do evento.
const emit = async (event) => {
  await evaluate(`window.__emitVokiaEvent(${JSON.stringify(event)})`)
  await sleep(RENDER_MS)
}
const agentState = (agent, state) => ({ type: 'agent-state', agent, state })
const failure = (message) => ({ type: 'error', message })
const decision = () => ({
  type: 'decision', id: DECISION_ID, agent: TEAM_AGENTS[0], kind: 'question', title: 'Escolher banco', detail: 'Qual banco usar?', options: ['SQLite', 'Postgres'], projectId: PROJECT_ID, itemId: null,
})
const setPending = (list) => evaluate(`${STORE('decisions')}.pending = ${JSON.stringify(list)}`)

try {
  await cdp.connect()
  await send('Page.enable')
  await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
  await openFresh()
  await emit(agentState('ember', 'thinking'))
  check('pré-condição: agente trabalhando sem decisão mostra o status de trabalho', (await evaluate(STATUS_JS)) === WORKING_TEXT, await evaluate(STATUS_JS))
  await emit(decision())
  check('decisão pendente com agente trabalhando: "Precisa de você" vence "trabalhando"', (await waitUntil(async () => (await evaluate(STATUS_JS)) === NEEDS_YOU_TEXT, 3000)) === true, await evaluate(STATUS_JS))
  await emit(failure('falhou'))
  check('erro com decisão pendente: "Algo quebrou" vence "Precisa de você"', (await waitUntil(async () => (await evaluate(STATUS_JS)) === ERROR_TEXT, 3000)) === true, await evaluate(STATUS_JS))
  await setPending([])
  check('decisão resolvida com erro ativo: continua "Algo quebrou"', (await evaluate(STATUS_JS)) === ERROR_TEXT, await evaluate(STATUS_JS))
} catch (error) {
  check('execução da suíte', false, error.message)
} finally {
  cdp.close()
}
const passed = results.filter(Boolean).length
console.log(`${passed === results.length ? 'PASSOU' : 'FALHOU'} · ${passed} de ${results.length} checks`)
process.exit(passed === results.length ? 0 : 1)
