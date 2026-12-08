// E2E do ciclo de vida do time (Etapa 15, Passo 0): ordem de início, pausas recarregadas e limpeza no stop().
// Front com IPC do Tauri stubado (dependência externa). Uso, com o Vite em :1420 e um Edge/Chrome com CDP em :9222:
//   node e2e/ciclo-vida.cdp.mjs
import { TEAM_LISTING_JS } from './time-fixture.mjs'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const CDP_PORT = Number(process.env.CICLO_CDP_PORT ?? 9222)
const APP_URL = process.env.CICLO_APP_URL ?? 'http://localhost:1420/'
const VOKIA_EVENT = 'vokia://event'
const CONNECTIVITY_POLL_INTERVAL_MS = 15000
const SETTLE_MS = 400
const READY_TIMEOUT_MS = 8000
const PROJECT_ID = 1
const PAUSED_AGENT = 'vexa'
const EXPECTED_VOKIA_LISTENERS = 2

const IPC_STUB = `(() => {
  window.__IPC_LOG__ = []
  window.__PAUSES__ = []
  window.__UNREGISTERED__ = []
  const liveTimers = new Set()
  const liveWindowListeners = new Set()
  const nativeSetInterval = window.setInterval.bind(window)
  const nativeClearInterval = window.clearInterval.bind(window)
  window.setInterval = (fn, ms, ...rest) => {
    const id = nativeSetInterval(fn, ms, ...rest)
    if (ms === ${CONNECTIVITY_POLL_INTERVAL_MS}) liveTimers.add(id)
    return id
  }
  window.clearInterval = (id) => {
    liveTimers.delete(id)
    nativeClearInterval(id)
  }
  const nativeAdd = window.addEventListener.bind(window)
  const nativeRemove = window.removeEventListener.bind(window)
  const connectivity = (type) => type === 'online' || type === 'offline'
  window.addEventListener = (type, listener, options) => {
    if (connectivity(type)) liveWindowListeners.add(type + ':' + listener.toString().length + ':' + (listener.__id ??= Math.random()))
    return nativeAdd(type, listener, options)
  }
  window.removeEventListener = (type, listener, options) => {
    if (connectivity(type)) liveWindowListeners.delete(type + ':' + listener.toString().length + ':' + listener.__id)
    return nativeRemove(type, listener, options)
  }
  window.__live = () => ({ timers: liveTimers.size, connectivityListeners: liveWindowListeners.size })
  let nextId = 1
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(event, eventId) { window.__UNREGISTERED__.push({ event, eventId }) },
  }
  window.__TAURI_INTERNALS__ = {
    transformCallback() { return nextId++ },
    unregisterCallback() {},
    invoke(cmd, args) {
      window.__IPC_LOG__.push({ cmd, event: args?.event })
      if (cmd === 'cli_problem') return Promise.resolve(null)
      if (cmd === 'list_agents') return Promise.resolve(${TEAM_LISTING_JS})
      if (cmd === 'check_connection') return Promise.resolve(true)
      if (cmd === 'list_agent_pauses') return Promise.resolve(window.__PAUSES__)
      if (cmd === 'get_settings') return Promise.resolve({})
      if (cmd === 'list_projects') return Promise.resolve([{ id: ${PROJECT_ID}, name: 'ciclo-e2e', path: 'C:/ciclo-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }])
      if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
      if (cmd === 'plugin:event|listen') return Promise.resolve(nextId++)
      return Promise.resolve(null)
    },
  }
})()`

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: 'http://localhost:1420' })
const { evaluate, send } = cdp
const results = []

function check(name, passed, detail = '') {
  results.push(passed)
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}

const ipcLog = () => evaluate('window.__IPC_LOG__')
const indexOfCall = (log, predicate) => log.findIndex(predicate)
const pausedKeys = () => evaluate(`${STORE('agentControl')}.pausedList.map((pause) => pause.agent)`)

async function openFresh() {
  const navigation = await send('Page.navigate', { url: APP_URL })
  if (navigation.errorText) throw new Error(`falha ao abrir ${APP_URL}: ${navigation.errorText}`)
  await cdp.waitForAppMount()
  const ready = await waitUntil(() => evaluate(`window.__IPC_LOG__.some((call) => call.event === '${VOKIA_EVENT}')`), READY_TIMEOUT_MS)
  if (!ready) throw new Error('o time não começou a escutar o evento da Vokia')
  await sleep(SETTLE_MS)
}

async function startupOrder() {
  console.log('# 1 início: pausas e histórico antes da escuta, sem acúmulo')
  await openFresh()
  const log = await ipcLog()
  const history = indexOfCall(log, (call) => call.cmd === 'load_history')
  const pauses = indexOfCall(log, (call) => call.cmd === 'list_agent_pauses')
  const vokiaListens = log.map((call, index) => (call.cmd === 'plugin:event|listen' && call.event === VOKIA_EVENT ? index : -1)).filter((index) => index >= 0)
  const teamListen = vokiaListens.at(-1)
  check('histórico e pausas são carregados antes de o time começar a escutar o evento', history >= 0 && pauses >= 0 && history < teamListen && pauses < teamListen, { history, pauses, teamListen })
  check('pausas e histórico são carregados uma vez cada no início', log.filter((call) => call.cmd === 'list_agent_pauses').length === 1 && log.filter((call) => call.cmd === 'load_history').length === 1)
  check('o evento da Vokia tem duas escutas: a do time e a do uso do plano', vokiaListens.length === EXPECTED_VOKIA_LISTENERS, vokiaListens.length)
  const live = await evaluate('window.__live()')
  check('um único temporizador de conectividade e um par online/offline ativos', live.timers === 1 && live.connectivityListeners === 2, live)
}

async function reloadedPauses() {
  console.log('# 2 restoreHistory chamado de fora recarrega as pausas')
  const before = (await ipcLog()).filter((call) => call.cmd === 'list_agent_pauses').length
  await evaluate(`window.__PAUSES__ = [{ projectId: ${PROJECT_ID}, agent: '${PAUSED_AGENT}' }]`)
  await evaluate(`${STORE('team')}.restoreHistory()`)
  check('após restoreHistory o agente pausado no backend aparece pausado', JSON.stringify(await pausedKeys()) === JSON.stringify([PAUSED_AGENT]), await pausedKeys())
  const after = (await ipcLog()).filter((call) => call.cmd === 'list_agent_pauses').length
  check('restoreHistory consulta as pausas exatamente uma vez', after - before === 1, { before, after })
  await evaluate('window.__PAUSES__ = []')
  await evaluate(`${STORE('team')}.restoreHistory()`)
  check('após a pausa sumir no backend, restoreHistory limpa a pausa local', JSON.stringify(await pausedKeys()) === '[]', await pausedKeys())
}

async function stopCleansUp() {
  console.log('# 3 stop() ao desmontar o app libera ouvinte de evento, temporizador e eventos de rede')
  await evaluate(`document.querySelector('#app').__vue_app__.unmount()`)
  await sleep(SETTLE_MS)
  const live = await evaluate('window.__live()')
  const unregistered = await evaluate(`window.__UNREGISTERED__.filter((entry) => entry.event === '${VOKIA_EVENT}').length`)
  check('as duas escutas do evento da Vokia são removidas', unregistered === EXPECTED_VOKIA_LISTENERS, unregistered)
  check('o temporizador de conectividade é limpo', live.timers === 0, live)
  check('os eventos online/offline da janela são removidos', live.connectivityListeners === 0, live)
}

try {
  await cdp.connect()
  await send('Page.enable')
  await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
  await startupOrder()
  await reloadedPauses()
  await stopCleansUp()
} catch (error) {
  check('execução da suíte', false, error.message)
} finally {
  cdp.close()
}
const passed = results.filter(Boolean).length
console.log(`${passed === results.length ? 'PASSOU' : 'FALHOU'} · ${passed} de ${results.length} checks`)
process.exit(passed === results.length ? 0 : 1)
