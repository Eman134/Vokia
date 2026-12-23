// E2E de aceite da OR-10: com max_instances = 2 e duas delegações paralelas ao mesmo agente, a tela mostra a base e a
// réplica trabalhando ao mesmo tempo. Uso (via replicas-rodar.sh): node e2e/replicas.cdp.mjs <pre|run|post|report|restore> <fase>
// App Tauri real, MCP real e CLI falso: o líder chama `delegate` duas vezes na mesma resposta (comando "ferramentas [...]")
// e cada instância trabalha 6 s (comando "trabalhe 6s"). Prova: store do time (estados), nome de exibição da réplica,
// lista de cópias na tela (DOM) e intervalos início/fim das duas sessões no log do CLI falso.
// Formas de falha cobertas: segunda delegação enfileirada na mesma instância (sem réplica), réplica sem nome de exibição,
// réplica não visível na lista da tela, instâncias que não se sobrepõem no tempo.
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio, DELEGATE_BRIEF, STEP_TIMEOUT_MS } from './orq-aceite-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eorq10'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-replicas'
const WORK_REQUEST = 'trabalhe 6s'
const SAMPLE_MS = 200
const SETTLE_MS = 1500
const IDLE_STATE = 'idle'
const COPIES_TIMEOUT_MS = 5000
const NAVIGATION_TIMEOUT_MS = 15000
const WORK_ITEM_TITLES = ['Trabalho A', 'Trabalho B']
// A linha do agente ocupado mostra "enviando" e depois "pensando"; o teste pode amostrar qualquer um dos dois.
const BUSY_ROW_RE = /pensando|enviando/
const AGENTS_TAB_LABEL = 'Agentes'
const CONVERSATIONS_PAGE = 'work-hub'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-replicas.md',
  title: 'Réplicas do mesmo agente trabalhando juntas (OR-10)',
  scriptName: 'replicas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/replicas-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke } = cdp
const apoio = createApoio({ cdp, fakeDir: process.env.FAKE_CLAUDE_DIR, folderName: 'vokia-e2e-orq10' })

const snapshotJs = (base, replica, replicaName, baseName) => `(() => {
  const states = ${STORE('team')}.states
  const copies = [...document.querySelectorAll('ul[aria-label^="Cópias"] li')].map((li) => li.innerText.trim())
  return { base: states[${JSON.stringify(base)}], replica: states[${JSON.stringify(replica)}], h1: document.querySelector('h1')?.innerText, replicaName: ${STORE('roster')}.nameOf(${JSON.stringify(replica)}), copies, baseRow: [...document.querySelectorAll('aside button')].find((button) => button.innerText.includes(${JSON.stringify(baseName)}) && button.innerText.includes('cópia'))?.innerText.trim() ?? null, screenHasReplicaName: document.body.innerText.includes(${JSON.stringify(replicaName)}) }
})()`

async function run() {
  const { projectId, leader, implementers, nameOf } = await apoio.setupMap({ execMode: 'paralelo', maxInstances: 2 })
  const base = implementers.find((id) => id === 'vexa') ?? implementers[0]
  const replica = `${base}-2`
  const baseName = nameOf(base)
  const rows = await apoio.ok('get_orchestration', { projectId })
  check('preparo: max_instances = 2 gravado para o agente base e a seta é de execução paralela', rows.placements.find((p) => p.agentId === base)?.maxInstances === 2 && rows.edges.find((edge) => edge.fromNode === leader && edge.toNode === base)?.syncMode === 'assincrona', rows.placements)

  const onConversations = await waitUntil(async () => {
    await evaluate(`${STORE('projects')}.load()`)
    await evaluate(`${STORE('navigation')}.openConversation()`)
    return (await evaluate(`${STORE('navigation')}.page`)) === CONVERSATIONS_PAGE ? true : null
  }, NAVIGATION_TIMEOUT_MS)
  // A lista de agentes (com as cópias) fica na aba Agentes da barra lateral; a aba Canais abre primeiro.
  await evaluate(`[...document.querySelectorAll('aside [role=tab]')].find((tab) => tab.innerText.startsWith(${JSON.stringify(AGENTS_TAB_LABEL)}))?.click()`)
  check('a tela de Conversas (lista de agentes) está aberta durante o teste', onConversations === true, await evaluate(`${STORE('navigation')}.page`))
  // Duas delegações ao mesmo agente só são duas se tiverem itens diferentes: o mesmo tipo e item na resposta vira uma só.
  const items = await Promise.all(WORK_ITEM_TITLES.map((title) => apoio.ok('create_backlog_item', { projectId, request: { title, description: null, origin: 'usuario', links: [] } })))
  const request = `ferramentas ${JSON.stringify([...items.map((item) => ['delegate', { agent: baseName, task: WORK_REQUEST, item_id: item.id, ...DELEGATE_BRIEF }])])}`
  const trail = []
  const sent = invoke('send_request', { text: request, to: leader, projectId, runId: null, itemId: null })
  const together = await waitUntil(async () => {
    const sample = await evaluate(snapshotJs(base, replica, `${baseName} 2`, baseName))
    return sample.base !== undefined && sample.base !== IDLE_STATE && sample.replica !== undefined && sample.replica !== IDLE_STATE ? sample : null
  }, STEP_TIMEOUT_MS)
  check('as duas instâncias aparecem ocupadas ao mesmo tempo no store do time (base e réplica fora de "idle")', together !== null, together)
  check(`o nome de exibição da réplica é "${baseName} 2"`, together?.replicaName === `${baseName} 2`, together?.replicaName)
  const withCopies = await waitUntil(async () => {
    const sample = await evaluate(snapshotJs(base, replica, `${baseName} 2`, baseName))
    trail.push([sample.h1, sample.base, sample.replica, sample.copies.length])
    return sample.copies.length === 1 && sample.baseRow !== null ? sample : null
  }, COPIES_TIMEOUT_MS)
  const diagnosis = withCopies ?? { trail: trail.slice(0, 12), sample: await evaluate(snapshotJs(base, replica, `${baseName} 2`, baseName)), backendCopies: (await invoke('list_agent_copies', { projectId })).ok, store: await evaluate(`${STORE('agentCopies')}?.copies ?? null`), h1: await evaluate(`document.querySelector('h1')?.innerText ?? null`), nav: await evaluate(`${STORE('navigation')}.current ?? Object.keys(${STORE('navigation')}.$state)`), aside: await evaluate(`document.querySelector('aside')?.innerText.slice(0, 300) ?? null`), stores: await evaluate(`[...document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.keys()]`), lists: await evaluate(`[...document.querySelectorAll('ul')].map((ul) => ul.getAttribute('aria-label'))`) }
  check('na tela, a linha do agente base mostra "1 cópia" e a lista "Cópias de <base>" traz a cópia "<base> 2" enquanto as duas trabalham', withCopies !== null && withCopies.baseRow.includes('1 cópia') && BUSY_ROW_RE.test(withCopies.baseRow) && withCopies.copies[0].startsWith(`${baseName} 2`), diagnosis)
  await sent
  await waitUntil(async () => ((await evaluate(`Object.values(${STORE('team')}.states).every((state) => state === '${IDLE_STATE}')`)) ? true : null), STEP_TIMEOUT_MS)
  await sleep(SETTLE_MS)

  const calls = apoio.agentCalls().filter((call) => apoio.isAgent(call, baseName) && call.message.includes(WORK_REQUEST))
  const pids = [...new Set(calls.map((call) => call.pid))]
  check('duas sessões distintas (dois processos) atenderam as duas delegações', pids.length === 2, calls.map((call) => [call.pid, call.session_id]))
  const [first, second] = pids.map((pid) => calls.find((call) => call.pid === pid))
  check('os intervalos de trabalho das duas sessões se sobrepõem no tempo (log do CLI falso)', first?.start < second?.end && second?.start < first?.end, [first && [first.start, first.end], second && [second.start, second.end]])
  const noteNames = (await apoio.events()).filter((event) => event.type === 'agent-named' && event.agent === replica).map((event) => event.name)
  check(`o backend anunciou o nome "${baseName} 2" para a réplica (evento agent-named)`, noteNames.includes(`${baseName} 2`, baseName), noteNames)
}

async function main() {
  if (COMMAND === 'report') return kit.report()
  if (COMMAND === 'restore' || COMMAND === 'post') return
  if (COMMAND === 'pre') {
    resetDataDir()
    apoio.prepareFake()
    return
  }
  try {
    await cdp.connect()
    await cdp.waitForAppMount()
    await apoio.installEventCapture()
    await run()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
