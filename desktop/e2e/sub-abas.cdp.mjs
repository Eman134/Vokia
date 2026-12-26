// E2E SA-3 das sub-abas Conversa e Terminal. Uso (via sub-abas-rodar.sh): node e2e/sub-abas.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real com o CLI falso. Verifica por texto, aria-label, aria-selected, aria-pressed, data-kind e contagem; nunca por cor.
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-sub-abas'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2esubabas'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const TABS_LABEL = 'Abas da conversa'
const NO_AGENT_TEXT = 'Escolha um agente na lista para ver o terminal dele.'
const EMPTY_TERMINAL_TEXT = 'Nenhuma saída ainda.'
const PERMISSION_STRIP = 'Ember espera sua permissão.'
const ANSWER_LABEL = 'Responder em Conversa'
const SIMULATED_LOAD_FAILURE = 'falha simulada E2E'
const LOAD_ERROR_PREFIX = 'Não foi possível carregar o console: '
const SECRET_SENTINELS = ['ghp_e2eFakeToken', 'e2e-fake-bearer', 'PENSAMENTO_E2E']
const WIDE = { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false }
const NARROW = { width: 900, height: 900, deviceScaleFactor: 1, mobile: false }
const FILL_MESSAGES = 60
const UI_TIMEOUT_MS = 6000
const PERMISSION_TIMEOUT_MS = 15000
const TURN_TIMEOUT_MS = 60000
const SAMPLE_GAP_MS = 2500
const SETTLE_MS = 500
const PROJECT_SYMBOL = 'folder'
const SECOND_PROJECT = 'Segundo projeto sub-abas'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-sub-abas.md',
  title: 'Sub-abas Conversa e Terminal (SA-3)',
  scriptName: 'sub-abas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/sub-abas-rodar.sh fake',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const TEAM = STORE('team')
const FEED = STORE('feed')
const CONSOLE = STORE('console')
const PROJECTS = STORE('projects')
const TABLIST = `document.querySelector('[role="tablist"][aria-label="${TABS_LABEL}"]')`
const TAB = (label) => `[...${TABLIST}.querySelectorAll('[role="tab"]')].find((tab) => tab.textContent.trim() === ${JSON.stringify(label)})`
const TERMINAL = (name) => `document.querySelector('section[aria-label="Terminal de ${name}"]')`
const TERMINAL_ITEMS = (name) => `[...${TERMINAL(name)}.querySelectorAll('li[data-kind]')]`
const selectedTabLabel = () => evaluate(`[...document.querySelectorAll('[role="tablist"] [role="tab"]')].find((tab) => tab.getAttribute('aria-selected') === 'true')?.textContent.trim() ?? null`)
const ASIDE_BUTTON = (label) => `[...document.querySelectorAll('aside button')].find((button) => button.getAttribute('aria-label') === ${JSON.stringify(label)})`
const CONVERSATION_BODY = `document.querySelector('[data-testid="conversation-screen"]').closest('section').querySelector('section.overflow-y-auto')`
const PERMISSION_ROOT = `document.querySelector('[data-testid="permission-card"], [data-testid="permission-inline"]')`
const FILTER_BUTTON = (label) => `[...document.querySelectorAll('[role="group"][aria-label="Filtrar saída"] button')].find((button) => button.textContent.trim() === ${JSON.stringify(label)})`

const resetFake = (config = {}) => {
  mkdirSync(join(OUT_DIR, 'fake'), { recursive: true })
  writeFileSync(FAKE_CONFIG, JSON.stringify(config))
}
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(`Boolean(${expression})`)) ? true : null), timeout)
const idle = () => evaluate(`Object.values(${TEAM}.states).every((state) => state === 'idle')`)
const waitIdle = async () => {
  await waitUntil(async () => ((await idle()) ? true : null), TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS * 3)
  await waitUntil(async () => ((await idle()) ? true : null), TURN_TIMEOUT_MS)
}
// O destinatário vai em `to`: o texto com "@ember" chegaria ao CLI falso com o prefixo e não casaria com os comandos dele.
const submit = (text, to) => evaluate(`void ${TEAM}.send(${JSON.stringify(text)}, ${JSON.stringify(to)})`)

async function openScreen(name) {
  await clickElement(ASIDE_BUTTON(`Abrir conversa de ${name}`))
  await sleep(SETTLE_MS)
}
async function openGeneral() {
  await clickElement(ASIDE_BUTTON('Abrir canal #geral'))
  await sleep(SETTLE_MS)
}
async function openTab(label) {
  await clickElement(TAB(label))
  await sleep(SETTLE_MS)
}
const tabs = () =>
  evaluate(`[...${TABLIST}.querySelectorAll('[role="tab"]')].map((tab) => ({ label: tab.textContent.trim(), selected: tab.getAttribute('aria-selected'), disabled: tab.getAttribute('aria-disabled') }))`)
const itemCount = (name) => evaluate(`${TERMINAL_ITEMS(name)}.length`)
const itemKinds = (name) => evaluate(`${TERMINAL_ITEMS(name)}.map((item) => item.dataset.kind)`)
const pressedFilter = () => evaluate(`[...document.querySelectorAll('[role="group"][aria-label="Filtrar saída"] button')].filter((button) => button.getAttribute('aria-pressed') === 'true').map((button) => button.textContent.trim())`)
const terminalText = (name) => evaluate(`${TERMINAL(name)}?.innerText ?? null`)
const pageText = () => evaluate('document.body.innerText')

const RUN = {
  async fake() {
    resetFake()
    await selectBaseProject(evaluate)
    await send('Emulation.setDeviceMetricsOverride', WIDE)
    await evaluate(`${STORE('navigation')}.openConversation()`)
    await waitFor(`document.querySelector('[data-testid="conversation-screen"]')`)
    await sleep(SETTLE_MS)

    // (1) abas ao abrir
    const initial = await tabs()
    const conversa = initial.find((tab) => tab.label === 'Conversa')
    const terminal = initial.find((tab) => tab.label === 'Terminal')
    check('1: ao abrir, "Conversa" está com aria-selected="true"', conversa?.selected === 'true', initial)
    check('1: "Terminal" está com aria-selected="false" e sem aria-disabled', terminal?.selected === 'false' && terminal.disabled === null, initial)

    // (2) saída real do agente da tela, crescendo; (3) sem segredos
    await openScreen('Ember')
    await openTab('Terminal')
    check('2: aba Terminal da Ember mostra a seção "Terminal de Ember"', (await evaluate(`Boolean(${TERMINAL('Ember')})`)) === true)
    await submit('trabalhe 8s', 'ember')
    await waitFor(`${TERMINAL_ITEMS('Ember')}.length > 0`, PERMISSION_TIMEOUT_MS)
    const first = await itemCount('Ember')
    await sleep(SAMPLE_GAP_MS)
    const second = await itemCount('Ember')
    check('2: as linhas li[data-kind] do terminal crescem entre duas amostras durante o turno', second > first, { first, second })
    await waitIdle()
    const text = await terminalText('Ember')
    check('3: nenhuma sentinela de segredo nem o pensamento aparece no terminal', SECRET_SENTINELS.every((sentinel) => !text.includes(sentinel)), SECRET_SENTINELS.filter((sentinel) => text.includes(sentinel)))
    const emberKinds = await itemKinds('Ember')
    check('3: o terminal tem linhas de ferramenta (a saída é a real, não vazia)', emberKinds.includes('tool'), emberKinds)

    // (4) filtro e volta a Tudo ao trocar de agente
    await clickElement(FILTER_BUTTON('Erros'))
    await sleep(SETTLE_MS)
    const onlyErrors = await itemKinds('Ember')
    check('4: filtro "Erros" esconde as linhas de ferramenta', onlyErrors.every((kind) => kind === 'error' || kind === 'failed') && !onlyErrors.includes('tool'), onlyErrors)
    check('4: com "Erros" ativo o botão pressionado é "Erros"', (await pressedFilter()).join() === 'Erros', await pressedFilter())
    await openScreen('Vexa')

    // (5) tela do Vexa: nada da Ember
    check('4: ao trocar de agente o filtro volta a "Tudo"', (await pressedFilter()).join() === 'Tudo', await pressedFilter())
    check('5: terminal do Vexa não tem linhas geradas pela Ember', (await itemCount('Vexa')) === 0 && (await terminalText('Vexa')).includes(EMPTY_TERMINAL_TEXT), await terminalText('Vexa'))
    await openScreen('Ember')
    check('4: voltando à Ember o filtro continua em "Tudo" e as linhas voltam', (await pressedFilter()).join() === 'Tudo' && (await itemCount('Ember')) === emberKinds.length, { pressed: await pressedFilter(), count: await itemCount('Ember'), expected: emberKinds.length })

    // (6) Todos/canal: pede para escolher um agente
    await openGeneral()
    check('6: em #geral, aba Terminal mostra "Escolha um agente na lista para ver o terminal dele."', (await pageText()).includes(NO_AGENT_TEXT), (await pageText()).slice(-300))
    check('6: em #geral não existe section[aria-label^="Terminal de "]', (await evaluate(`document.querySelector('section[aria-label^="Terminal de "]') === null`)) === true)
    await evaluate(`${STORE('channels')}.create('subabas', ['vexa', 'kairo']).then((channel) => ${FEED}.showScreen({ kind: 'channel', channel: channel.id }))`)
    await sleep(SETTLE_MS)
    check('6: em canal criado a mensagem é a mesma e não há terminal de agente', (await pageText()).includes(NO_AGENT_TEXT) && (await evaluate(`document.querySelector('section[aria-label^="Terminal de "]') === null`)) === true)

    // (12 parte) o ícone de terminal abre a aba Terminal (o painel lateral foi removido na SA-4)
    await openTab('Conversa')
    await openScreen('Ember')
    await submit('trabalhe 6s', 'ember')
    await waitFor(`document.querySelector('[role="status"][aria-label="Ember está pensando"]')`, PERMISSION_TIMEOUT_MS)
    await clickElement(`document.querySelector('button[aria-label="Abrir console de Ember"]')`)
    await waitFor(TERMINAL('Ember'))
    check('12: "Abrir console" do cartão pensando abre a aba Terminal da Ember, sem painel lateral', (await selectedTabLabel()) === 'Terminal' && (await evaluate(`document.querySelector('aside[aria-label^="Console de "]') === null`)) === true, await selectedTabLabel())
    await openTab('Conversa')
    await waitIdle()
    await clickElement(ASIDE_BUTTON('Console de Ember'))
    await waitFor(TERMINAL('Ember'))
    check('12: o ícone "Console de Ember" da lista também abre a aba Terminal da Ember', (await selectedTabLabel()) === 'Terminal', await selectedTabLabel())
    await openTab('Conversa')
    await sleep(SETTLE_MS)

    // (8) a rolagem da conversa sobrevive à troca de aba
    await evaluate(`(() => { const feed = ${FEED}; for (let i = 0; i < ${FILL_MESSAGES}; i += 1) feed.feed.push({ type: 'message', from: 'user', to: 'ember', text: 'enchimento-' + i, time: Date.now(), projectId: null }) })()`)
    await sleep(SETTLE_MS)
    await evaluate(`${CONVERSATION_BODY}.scrollTop = 0`)
    await sleep(SETTLE_MS)
    const before = await evaluate(`({ top: ${CONVERSATION_BODY}.scrollTop, scrolls: ${CONVERSATION_BODY}.scrollHeight > ${CONVERSATION_BODY}.clientHeight })`)
    await openTab('Terminal')
    await openTab('Conversa')
    const after = await evaluate(`${CONVERSATION_BODY}.scrollTop`)
    check('8: o corpo da conversa rola e foi levado ao topo antes da troca', before.scrolls === true && before.top === 0, before)
    check('8: depois de ir a Terminal e voltar a Conversa o scrollTop continua no topo (v-show, não v-if)', after === before.top, { before: before.top, after })

    // (9) permissão: faixa no terminal, só para o agente que espera
    await openTab('Terminal')
    await submit('rode git push', 'ember')
    await waitFor(`${PERMISSION_ROOT}`, PERMISSION_TIMEOUT_MS)
    check('9: com a aba Terminal aberta aparece "Ember espera sua permissão."', (await terminalText('Ember')).includes(PERMISSION_STRIP), await terminalText('Ember'))
    await openScreen('Vexa')
    check('9: o terminal do Vexa não mostra a faixa de permissão da Ember', !(await terminalText('Vexa')).includes('espera sua permissão'), await terminalText('Vexa'))
    await openScreen('Ember')
    await clickElement(`[...document.querySelectorAll('button')].find((button) => button.textContent.trim() === ${JSON.stringify(ANSWER_LABEL)})`)
    await sleep(SETTLE_MS)
    check('9: "Responder em Conversa" volta à aba Conversa', (await tabs()).find((tab) => tab.label === 'Conversa')?.selected === 'true', await tabs())
    check('9: o pedido de permissão está visível na aba Conversa', (await evaluate(`${PERMISSION_ROOT} !== null && ${PERMISSION_ROOT}.getBoundingClientRect().height > 0`)) === true)
    await evaluate(`[...${PERMISSION_ROOT}.querySelectorAll('button')].find((button) => button.textContent.trim().startsWith('Negar'))?.click()`)
    await waitIdle()
    await openTab('Terminal')
    check('9: depois de decidir a faixa de permissão não volta', !(await terminalText('Ember')).includes(PERMISSION_STRIP), await terminalText('Ember'))

    // (11) tela estreita: três abas
    await send('Emulation.setDeviceMetricsOverride', NARROW)
    await sleep(SETTLE_MS * 2)
    check('11: abaixo de 64rem as abas são Conversa, Terminal e Fila', (await tabs()).map((tab) => tab.label).join() === 'Conversa,Terminal,Fila', await tabs())
    await openTab('Fila')
    check('11: "Fila" abre a fila', (await evaluate(`document.querySelector('section[aria-label^="Fila"]') !== null`)) === true)
    await openTab('Terminal')
    check('11: "Terminal" abre o terminal da Ember', (await evaluate(`Boolean(${TERMINAL('Ember')})`)) === true)
    await openTab('Conversa')
    check('11: voltar a "Conversa" mostra a conversa', (await evaluate(`${CONVERSATION_BODY}.offsetParent !== null`)) === true)
    await send('Emulation.setDeviceMetricsOverride', WIDE)
    await sleep(SETTLE_MS)

    // erro de carga aparece e pode ser dispensado
    let failLoads = true
    // O Tauri cai para postMessage quando o fetch do IPC falha; por isso a falha é uma resposta de erro do protocolo (Tauri-Response: error).
    const errorResponse = {
      responseCode: 200,
      responseHeaders: [
        { name: 'Content-Type', value: 'application/json' },
        { name: 'Tauri-Response', value: 'error' },
        { name: 'Access-Control-Allow-Origin', value: '*' },
        { name: 'Access-Control-Expose-Headers', value: 'Tauri-Response' },
      ],
      body: Buffer.from(JSON.stringify(SIMULATED_LOAD_FAILURE)).toString('base64'),
    }
    cdp.on('Fetch.requestPaused', ({ requestId }) => {
      void send(failLoads ? 'Fetch.fulfillRequest' : 'Fetch.continueRequest', failLoads ? { requestId, ...errorResponse } : { requestId })
    })
    await send('Fetch.enable', { patterns: [{ urlPattern: '*agent_console*', requestStage: 'Request' }] })
    await openTab('Terminal')
    await openScreen('Kairo')
    await waitFor(`${TERMINAL('Kairo')}?.innerText.includes(${JSON.stringify(LOAD_ERROR_PREFIX)})`, PERMISSION_TIMEOUT_MS)
    check(`erro de carga: o terminal da Kairo mostra "${LOAD_ERROR_PREFIX}${SIMULATED_LOAD_FAILURE}"`, (await terminalText('Kairo')).includes(`${LOAD_ERROR_PREFIX}${SIMULATED_LOAD_FAILURE}`), await terminalText('Kairo'))
    failLoads = false
    await send('Fetch.disable')

    // (7) recarregar a página: linhas de antes, sem repetição, sem painel lateral
    const seqsBefore = await evaluate(`${CONSOLE}.entriesOf('ember').map((entry) => entry.seq)`)
    await send('Page.reload', {})
    await sleep(SETTLE_MS * 4)
    await waitForAppMount()
    await selectBaseProject(evaluate)
    await send('Emulation.setDeviceMetricsOverride', WIDE)
    await evaluate(`${STORE('navigation')}.openConversation()`)
    await waitFor(`document.querySelector('[data-testid="conversation-screen"]')`)
    await openScreen('Ember')
    await openTab('Terminal')
    await waitFor(`${TERMINAL_ITEMS('Ember')}.length > 0`)
    const seqsAfter = await evaluate(`${CONSOLE}.entriesOf('ember').map((entry) => entry.seq)`)
    check('7: depois de recarregar, as linhas de antes aparecem no terminal da Ember', (await itemCount('Ember')) > 0 && seqsAfter.length > 0 && seqsBefore.length > 0 && seqsAfter.length === seqsBefore.length, { before: seqsBefore.length, after: seqsAfter.length, dom: await itemCount('Ember') })
    check('7: sem repetição (todos os seq são únicos)', new Set(seqsAfter).size === seqsAfter.length, seqsAfter)
    check('7: nenhum painel lateral aside[aria-label^="Console de "] foi aberto pela aba', (await evaluate(`document.querySelector('aside[aria-label^="Console de "]') === null`)) === true)

    // (10) trocar de projeto com a aba Terminal aberta
    const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-subabas-'))
    const created = await invoke('create_project', { input: { name: SECOND_PROJECT, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
    if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
    await evaluate(`${PROJECTS}.load().then(() => ${PROJECTS}.select(${created.ok.id}))`)
    await sleep(SETTLE_MS * 3)
    await openScreen('Ember')
    check('10: com a aba Terminal aberta, o outro projeto não mostra linhas do anterior', (await itemCount('Ember')) === 0 && (await terminalText('Ember')).includes(EMPTY_TERMINAL_TEXT), await terminalText('Ember'))
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
