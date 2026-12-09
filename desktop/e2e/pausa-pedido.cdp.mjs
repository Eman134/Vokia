// E2E funcional: pedido para agente pausado não sai para o agente; quando ele volta, o pedido sai.
// App Tauri real com o CLI falso (dados isolados). Uso:
//   bash e2e/time-dinamico-app.sh start && node e2e/time-dinamico-preparar.mjs && node e2e/pausa-pedido.cdp.mjs
import { join } from 'node:path'
import { fakeCli } from './fake-cli-comum.mjs'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const PAUSED_AGENT = 'vexa'
const PAUSED_ROLE = 'You are Vexa'
const REQUEST_TEXT = 'pausa-e2e: pedido para o Vexa pausado'
const QUIET_MS = 4000
const DRAIN_TIMEOUT_MS = 60000
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR ?? join('e2e', 'evidencias-50b', 'fake')

const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
const { evaluate, invoke } = cdp
const fake = fakeCli(FAKE_DIR)
const results = []

function check(name, passed, detail = '') {
  results.push(passed)
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}

const vexaCalls = () => fake.agentCalls().filter((entry) => entry.role.startsWith(PAUSED_ROLE) && entry.message.includes(REQUEST_TEXT))
const queueLength = () => evaluate(`${STORE('team')}.queue.length`)
const pausedAgents = async () => ((await invoke('list_agent_pauses')).ok ?? []).map((pause) => pause.agent)

try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await selectBaseProject(evaluate)
  fake.reset({})

  if ((await pausedAgents()).includes(PAUSED_AGENT)) {
    await evaluate(`${STORE('feed')}.togglePause('${PAUSED_AGENT}')`)
    await waitUntil(async () => !(await pausedAgents()).includes(PAUSED_AGENT), 10000)
  }
  await evaluate(`${STORE('feed')}.togglePause('${PAUSED_AGENT}')`)
  const paused = await waitUntil(async () => (await pausedAgents()).includes(PAUSED_AGENT), 10000)
  check('pré-condição: o Vexa está pausado no backend', paused === true, await pausedAgents())

  await evaluate(`${STORE('team')}.send('${REQUEST_TEXT}', '${PAUSED_AGENT}')`)
  await sleep(QUIET_MS)
  check('pedido para o Vexa pausado não sai para o agente (CLI não recebe a chamada)', vexaCalls().length === 0, vexaCalls().map((entry) => entry.message.slice(0, 80)))
  check('pedido para o Vexa pausado fica na fila', (await queueLength()) === 1, await queueLength())

  await evaluate(`${STORE('feed')}.togglePause('${PAUSED_AGENT}')`)
  const resumed = await waitUntil(async () => !(await pausedAgents()).includes(PAUSED_AGENT), 10000)
  check('Vexa volta da pausa (backend)', resumed === true, await pausedAgents())
  const drained = await waitUntil(async () => vexaCalls().length === 1 && (await queueLength()) === 0, DRAIN_TIMEOUT_MS)
  check('ao voltar, o pedido sai para o Vexa exatamente uma vez e a fila esvazia', drained === true, { calls: vexaCalls().length, queue: await queueLength() })
} catch (error) {
  check('execução da suíte', false, error.message)
} finally {
  cdp.close()
}
const passed = results.filter(Boolean).length
console.log(`${passed === results.length ? 'PASSOU' : 'FALHOU'} · ${passed} de ${results.length} checks`)
process.exit(passed === results.length ? 0 : 1)
