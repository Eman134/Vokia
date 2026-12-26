// E2E do console ao vivo (CV-8). Uso (via console-ao-vivo-rodar.sh): node e2e/console-ao-vivo.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real, CLI falso (`trabalhe Ns` escreve linhas stream-json aos poucos). Verifica por texto, aria-label, data-kind e contagem.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createComposer } from './composer-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-console-ao-vivo'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2econ'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')
const FAKE_LOG = join(OUT_DIR, 'fake', 'fake-log.jsonl')
const FAKE_OAUTH_TOKEN = 'oauth-e2e-fake-nao-usar'
const FAKE_BASE_URL = 'http://127.0.0.1:9/e2e-fake'
const SELECTED = process.env.CONSOLE_SCENARIOS?.split(/\s+/).filter(Boolean).map(Number) ?? null

const WORK_SECONDS = 8
const BUFFER_LINES = 500
const PREVIEW_LINES = 6
const BUFFER_TURNS = 56
const CARD_TIMEOUT_MS = 3000
const SAMPLE_GAP_MS = 2200
const TURN_TIMEOUT_MS = 60000
const UI_TIMEOUT_MS = 6000
const RELOAD_TIMEOUT_MS = 15000
const PERMISSION_TIMEOUT_MS = 15000
const SETTLE_MS = 400
const POLL_MS = 400
// Nunca podem aparecer: segredos, o pensamento e o old_string do Edit (só o new_string é exibido).
const SENTINELS = ['ghp_e2eFakeToken', 'e2e-fake-bearer', 'PENSAMENTO_E2E', 'ghp_e2eWriteToken', 'ANTIGO_E2E']
const EXPECTED_VISIBLE = ['CONTEUDO_SECRETO_E2E', 'CONTEUDO_VISIVEL_E2E', 'NOVO_E2E']
const FAIL_TEXT = 'erro simulado da CLI'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-console-ao-vivo.md',
  title: 'Console ao vivo do agente (CV-8)',
  scriptName: 'console-ao-vivo.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/console-ao-vivo-rodar.sh fake',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const composer = createComposer(cdp)

const TEAM = STORE('team')
const CONSOLE = STORE('console')
const PROJECTS = STORE('projects')
const DECISIONS = STORE('decisions')
const CONVERSATION_TAB = STORE('conversationTab')
const PANEL = `document.querySelector('section[aria-label^="Terminal de "]')`
const CARD = (name) => `document.querySelector('[role="status"][aria-label="${name} está pensando"]')`
const CARD_BUTTON = (name) => `${CARD(name)}?.querySelector('button[aria-label="Abrir console de ${name}"]')`
const CARD_LINES = (name) => `(${CARD(name)}?.querySelectorAll('li[data-kind]').length ?? 0)`
const PANEL_ITEMS = `[...(${PANEL}?.querySelectorAll('li[data-kind]') ?? [])]`
const PANEL_KINDS = `${PANEL_ITEMS}.map((li) => li.dataset.kind)`
const PANEL_SCROLLER = `document.querySelector('section[aria-label^="Terminal de "] .overflow-y-auto')`
const PANEL_TITLE = `${PANEL}?.getAttribute('aria-label') ?? null`
const LIST_BUTTON = (name) => `[...document.querySelectorAll('aside li button')].find((b) => b.getAttribute('aria-label') === 'Console de ${name}')`
const PANEL_BUTTON = (text) => `[...(${PANEL}?.querySelectorAll('button') ?? [])].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`
const PERMISSION_ROOT = `document.querySelector('[data-testid="permission-card"], [data-testid="permission-inline"]')`

const screenshot = async (name) => {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}
const resetFake = (config = {}) => writeFileSync(FAKE_CONFIG, JSON.stringify(config))
const bodyHas = (text) => evaluate(`document.body.innerText.includes(${JSON.stringify(text)})`)
const idle = () => evaluate(`Object.values(${TEAM}.states).every((state) => state === 'idle')`)
const waitIdle = (timeout = TURN_TIMEOUT_MS) => waitUntil(async () => ((await idle()) ? true : null), timeout)
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const projectId = () => evaluate(`${PROJECTS}.selected.id`)
const storeSeqs = (agent) => evaluate(`${CONSOLE}.entriesOf('${agent}').map((entry) => entry.seq)`)
const backendSeqs = async (agent) => (await invoke('agent_console', { projectId: await projectId(), agent })).ok.map((entry) => entry.seq)
const allUnique = (list) => new Set(list).size === list.length
// O ícone de terminal da lista abre a aba Terminal do agente (o painel lateral saiu na SA-4).
const openConsole = async (name) => {
  await clickElement(LIST_BUTTON(name))
  return waitFor(`${PANEL_TITLE} === 'Terminal de ${name}'`)
}

// O CLI falso só reconhece o comando no começo do pedido: a menção "@ember " pela barra o quebra (^trabalhe).
// Por isso o destinatário vai em `to`, como em permissoes.cdp.mjs; o invoke fica em voo (o turno é observado pela UI).
const MENTION_RE = /^@(\S+) (.*)$/
async function sendText(text) {
  const [, agent, request] = MENTION_RE.exec(text)
  const args = JSON.stringify({ text: request, to: agent, projectId: await projectId() })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
}
async function runTurn(text) {
  await sendText(text)
  // O invoke volta antes do agent-state: sem esperar o início, o "tudo livre" inicial encerra o turno cedo demais.
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`, UI_TIMEOUT_MS)
  await sleep(SETTLE_MS * 2)
  await waitIdle()
  await sleep(SETTLE_MS)
}
async function pressEsc() {
  const key = { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 }
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...key })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...key })
  await sleep(SETTLE_MS)
}
const closeAllPanels = () => evaluate(`(() => { ${CONVERSATION_TAB}.reset(); ${DECISIONS}.setOpen(false) })()`)
const cardSample = (name) =>
  evaluate(`(() => {
    const card = ${CARD(name)}
    if (!card) return null
    const items = [...card.querySelectorAll('li[data-kind]')]
    return { kinds: items.map((li) => li.dataset.kind), texts: items.map((li) => li.textContent.trim()) }
  })()`)

const SCENARIO = {
  async 1() {
    resetFake()
    await sendText(`@ember trabalhe ${WORK_SECONDS}s`)
    const appeared = await waitFor(`Boolean(${CARD_BUTTON('Ember')})`, CARD_TIMEOUT_MS)
    check('1: em até 3 s o cartão "Ember está pensando" tem o botão "Abrir console de Ember"', appeared === true)
    const samples = []
    const hits = new Set()
    let sawOculto = false
    let sawWrite = false
    let sawEdit = false
    const seen = new Set()
    const first = await cardSample('Ember')
    await sleep(SAMPLE_GAP_MS)
    const second = await cardSample('Ember')
    const grew = first !== null && second !== null && JSON.stringify(second.texts) !== JSON.stringify(first.texts)
    check('1: duas amostras ≥ 2 s depois mostram linhas diferentes (stream, não só a resposta final)', grew, { first, second })
    samples.push(...[first, second].filter(Boolean))
    while (!(await idle())) {
      const sample = await cardSample('Ember')
      if (sample) samples.push(sample)
      const text = await evaluate('document.body.innerText')
      for (const sentinel of SENTINELS) if (text.includes(sentinel)) hits.add(sentinel)
      sawOculto ||= text.includes('[oculto]')
      sawWrite ||= text.includes('Write notas.txt')
      sawEdit ||= text.includes('Edit notas.txt')
      for (const expected of EXPECTED_VISIBLE) if (text.includes(expected)) seen.add(expected)
      await sleep(POLL_MS)
    }
    check(`1: o cartão nunca passa de ${PREVIEW_LINES} linhas`, samples.every((s) => s.kinds.length <= PREVIEW_LINES), samples.map((s) => s.kinds.length))
    check('1: o cartão nunca mostra linha "start"', samples.every((s) => !s.kinds.includes('start')))
    check('2: nenhum segredo, pensamento nem old_string do Edit (sentinelas proibidas) aparece no DOM durante o turno', hits.size === 0, [...hits])
    check('2: o conteúdo real de Write e Edit aparece no DOM (content do Write e new_string do Edit, sem old_string)', seen.size === EXPECTED_VISIBLE.length, [...seen])
    check('2: "[oculto]", "Write notas.txt" e "Edit notas.txt" aparecem durante o turno', sawOculto && sawWrite && sawEdit, { sawOculto, sawWrite, sawEdit })
    const stored = JSON.stringify(await evaluate(`${CONSOLE}.entriesOf('ember')`))
    check('2: o store do console também não guarda os segredos', SENTINELS.every((s) => !stored.includes(s)))
  },

  async 3() {
    resetFake()
    await closeAllPanels()
    await sendText(`@ember trabalhe ${WORK_SECONDS}s`)
    const reached = await waitFor(`${CARD_LINES('Ember')} >= 3`, TURN_TIMEOUT_MS)
    check('3: o cartão chegou a 3 linhas', reached === true)
    await clickElement(CARD_BUTTON('Ember'))
    const open = await waitFor(`${PANEL_TITLE} === 'Terminal de Ember'`)
    check('3: a aba Terminal da Ember abre no meio do turno', open === true)
    const kinds = await evaluate(PANEL_KINDS)
    check('3: o terminal mostra a linha "start" e as anteriores à abertura', kinds.includes('start') && kinds.length >= 3, kinds)
    await screenshot('03-terminal-ao-vivo.png')
    await waitIdle()
    await sleep(SETTLE_MS)
    const store = await storeSeqs('ember')
    const backend = await backendSeqs('ember')
    const domCount = await evaluate(`${PANEL_ITEMS}.length`)
    check('3: nenhuma linha repetida (seq únicas, iguais às do backend, uma li por seq)', allUnique(store) && JSON.stringify(store) === JSON.stringify(backend) && domCount === store.length, { store: store.length, backend: backend.length, dom: domCount })
  },

  async 4() {
    resetFake()
    await closeAllPanels()
    await sendText(`@ember trabalhe ${WORK_SECONDS}s`)
    await waitFor(`${CARD_LINES('Ember')} >= 3`, TURN_TIMEOUT_MS)
    const before = await backendSeqs('ember')
    await evaluate('location.reload()')
    await sleep(SETTLE_MS * 4)
    await waitForAppMount()
    await composer.installRequestLog()
    await waitFor(`Boolean(${LIST_BUTTON('Ember')})`, RELOAD_TIMEOUT_MS)
    const label = await evaluate(`${LIST_BUTTON('Ember')}?.getAttribute('aria-label') ?? null`)
    check('4: depois do reload a lista de agentes tem o botão de console da Ember', label !== null, label)
    check('4: o rótulo do botão na lista é "Console de Ember" (Hefesto 22; o cartão da conversa é que usa "Abrir console de X")', label === 'Console de Ember', label)
    await clickElement(LIST_BUTTON('Ember'))
    await waitFor(`${PANEL_TITLE} === 'Terminal de Ember'`)
    await sleep(SETTLE_MS)
    const shown = await storeSeqs('ember')
    check('4: as linhas de antes do reload estão no painel, sem repetição', before.every((seq) => shown.includes(seq)) && allUnique(shown), { before: before.length, shown: shown.length })
    await waitIdle()
  },

  async 5() {
    resetFake()
    await closeAllPanels()
    await runTurn(`@ember trabalhe ${WORK_SECONDS}s`)
    await openConsole('Ember')
    await sleep(SETTLE_MS)
    check('5: o cartão some ao fim do turno', (await evaluate(`${CARD('Ember')} === null`)) === true)
    check('5: a mensagem "Trabalhei 8s" está na conversa (a aba Terminal esconde o corpo da conversa)', await evaluate(`${TEAM}.feed.some((entry) => entry.type === 'message' && entry.text.includes('Trabalhei ${WORK_SECONDS}s'))`))
    const kinds = await evaluate(PANEL_KINDS)
    check('5: a última linha do terminal é "done"', kinds.at(-1) === 'done', kinds.at(-1))
    check('5: nenhum segredo no DOM com o terminal aberto', (await Promise.all(SENTINELS.map(bodyHas))).every((has) => !has))
  },

  async 6() {
    await closeAllPanels()
    resetFake({ fail: { match: 'quebra', text: FAIL_TEXT } })
    await runTurn('@ember quebra tudo')
    await openConsole('Ember')
    await sleep(SETTLE_MS)
    const last = await evaluate(`(() => { const li = ${PANEL_ITEMS}.at(-1); return li ? { kind: li.dataset.kind, text: li.querySelectorAll(':scope > span')[1].textContent } : null })()`)
    check('6: o terminal termina com "failed" iniciado por "falhou: "', last?.kind === 'failed' && last.text.startsWith('falhou: '), last)
    resetFake()
  },

  async 7() {
    resetFake()
    await closeAllPanels()
    await runTurn('@ember trabalhe 1s')
    await openConsole('Ember')
    const total = (await evaluate(PANEL_KINDS)).length
    await clickElement(PANEL_BUTTON('Erros'))
    await sleep(SETTLE_MS)
    const errors = await evaluate(PANEL_KINDS)
    check('7: "Erros" mostra só error/failed (e pelo menos uma)', errors.length > 0 && errors.every((k) => ['error', 'failed'].includes(k)), errors)
    await clickElement(PANEL_BUTTON('Ferramentas'))
    await sleep(SETTLE_MS)
    const tools = await evaluate(PANEL_KINDS)
    check('7: "Ferramentas" mostra só tool/output/permission (e pelo menos uma)', tools.length > 0 && tools.every((k) => ['tool', 'output', 'permission'].includes(k)), tools)
    await clickElement(PANEL_BUTTON('Tudo'))
    await sleep(SETTLE_MS)
    check('7: "Tudo" volta a lista inteira', (await evaluate(PANEL_KINDS)).length === total, total)
  },

  async 8() {
    resetFake()
    await closeAllPanels()
    await runTurn('@ember trabalhe 1s')
    await runTurn('@ember trabalhe 1s')
    await sendText(`@ember trabalhe ${WORK_SECONDS}s`)
    await waitFor(`Boolean(${CARD_BUTTON('Ember')})`, CARD_TIMEOUT_MS)
    await openConsole('Ember')
    await sleep(SETTLE_MS * 2)
    const overflow = await evaluate(`(() => { const s = ${PANEL_SCROLLER}; return s.scrollHeight > s.clientHeight })()`)
    check('8: o corpo do painel rola (há linhas suficientes)', overflow === true)
    await evaluate(`${PANEL_SCROLLER}.scrollTop = 0`)
    await sleep(SETTLE_MS)
    const countBefore = (await evaluate(PANEL_KINDS)).length
    await sleep(SAMPLE_GAP_MS * 2)
    const countAfter = (await evaluate(PANEL_KINDS)).length
    const top = await evaluate(`${PANEL_SCROLLER}.scrollTop`)
    check('8: chegaram linhas novas e o scrollTop não voltou ao fim', countAfter > countBefore && top <= 4, { countBefore, countAfter, top })
    check('8: aparece "Ir para o fim"', (await evaluate(`Boolean(${PANEL_BUTTON('Ir para o fim')})`)) === true)
    await clickElement(PANEL_BUTTON('Ir para o fim'))
    await sleep(SETTLE_MS * 2)
    const atEnd = await evaluate(`(() => { const s = ${PANEL_SCROLLER}; return s.scrollHeight - s.clientHeight - s.scrollTop <= 4 })()`)
    check('8: "Ir para o fim" leva ao fim e o botão some', atEnd === true && (await evaluate(`${PANEL_BUTTON('Ir para o fim')} === undefined`)) === true)
    await waitIdle()
  },

  async 10() {
    await closeAllPanels()
    await openConsole('Ember')
    await evaluate(`${DECISIONS}.setOpen(true)`)
    await sleep(SETTLE_MS)
    await pressEsc()
    check('10: com as decisões abertas, um Esc fecha o painel de decisões e a aba Terminal continua', (await evaluate(`${DECISIONS}.open`)) === false && (await evaluate(`${PANEL} !== null`)) === true)
  },

  async 11() {
    await closeAllPanels()
    await openConsole('Ember')
    const vexa = await openConsole('Vexa')
    check('11: abrir o terminal do Vexa com o da Ember aberto troca o título para "Terminal de Vexa"', vexa === true && (await evaluate(PANEL_TITLE)) === 'Terminal de Vexa')
  },

  async 12() {
    resetFake()
    await closeAllPanels()
    await sendText('@ember rode git push')
    const permitted = await waitFor(`Boolean(${PERMISSION_ROOT})`, PERMISSION_TIMEOUT_MS)
    check('12: a permissão de "git push" chegou', permitted === true)
    await openConsole('Ember')
    const texts = await evaluate(`${PANEL_ITEMS}.filter((li) => li.dataset.kind === 'permission').map((li) => li.textContent)`)
    check('12: linha permission "aguardando sua permissão: Bash git push" antes da resposta', texts.some((t) => t.includes('aguardando sua permissão: Bash git push')) && !(await bodyHas('Negado: git push')), texts)
    await evaluate(`[...${PERMISSION_ROOT}.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith('Negar'))?.click()`)
    await waitIdle()
    await closeAllPanels()
  },

  async 13() {
    await closeAllPanels()
    // Abrir um terminal seleciona o agente na conversa, e "Limpar" só existe em Todos e #geral.
    await evaluate(`${TEAM}.showScreen({ kind: 'all' })`)
    await sleep(SETTLE_MS)
    check('13: antes de limpar, o botão "Console" existe na lista', (await evaluate(`Boolean(${LIST_BUTTON('Ember')})`)) === true)
    await clickElement(`[...document.querySelectorAll('section header button')].find((b) => b.textContent.trim() === 'Limpar')`)
    await sleep(SETTLE_MS)
    await clickElement(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Limpar conversa')`)
    const cleared = await waitFor(`${CONSOLE}.entriesOf('ember').length === 0`, UI_TIMEOUT_MS * 2)
    check('13: depois de limpar, o store do console da Ember fica vazio', cleared === true)
    const backend = [...(await backendSeqs('ember')), ...(await backendSeqs('vexa'))]
    check('13: o buffer do backend também foi limpo', backend.length === 0, backend.length)
    await openConsole('Ember')
    check('13: reabrir o terminal não mostra linhas antigas', (await evaluate(PANEL_KINDS)).length === 0 && (await bodyHas('Nenhuma saída ainda.')))
    await closeAllPanels()
  },

  async 14() {
    await closeAllPanels()
    await runTurn('@ember trabalhe 1s')
    await clickElement(`[...document.querySelectorAll('aside li')].find((li) => li.textContent.includes('Ember')).querySelector('button')`)
    await sleep(SETTLE_MS)
    check('14: clicar no cartão do agente na lista não abre o console', (await evaluate(`${PANEL} === null`)) === true)
    check('14: clicar no cartão do agente abre a conversa dele', (await evaluate(`document.querySelector('[data-testid="conversation-screen"]')?.textContent.trim()`)) === 'Ember')
    await clickElement(`document.querySelector('button[aria-label="Mencionar Ember"]')`)
    await sleep(SETTLE_MS)
    const value = await evaluate(`document.querySelector('form input[role="combobox"]')?.value ?? ''`)
    check('14: o botão "Mencionar Ember" põe @ember na barra', value.toLowerCase().includes('@ember'), value)
    await composer.clear()
  },

  async 16() {
    resetFake()
    await closeAllPanels()
    await runTurn('@ember trabalhe 1s')
    await sendText(`@vexa trabalhe ${WORK_SECONDS}s`)
    await waitFor(`Boolean(${CARD_BUTTON('Vexa')})`, CARD_TIMEOUT_MS)
    await clickElement(CARD_BUTTON('Vexa'))
    await waitFor(`${PANEL_TITLE} === 'Terminal de Vexa'`)
    check('16: "Abrir console de Vexa" no cartão pensando abre a aba Terminal do Vexa', (await evaluate(PANEL_TITLE)) === 'Terminal de Vexa')
    await openConsole('Ember')
    const kinds = await evaluate(PANEL_KINDS)
    const ember = await storeSeqs('ember')
    const vexa = await storeSeqs('vexa')
    const dom = await evaluate(`${PANEL_ITEMS}.length`)
    check('16: trocar para o terminal da Ember mostra só as linhas dela (a última é "done")', kinds.at(-1) === 'done' && dom === ember.length && dom !== vexa.length, { last: kinds.at(-1), dom, ember: ember.length, vexa: vexa.length })
    await waitIdle()
  },

  async 20() {
    resetFake()
    await closeAllPanels()
    for (let turn = 0; turn < BUFFER_TURNS; turn += 1) await runTurn('@ember trabalhe 1s')
    const backend = await backendSeqs('ember')
    check(`20: o backend guarda no máximo ${BUFFER_LINES} linhas por agente`, backend.length === BUFFER_LINES, backend.length)
    check('20: as linhas guardadas estão em ordem e sem repetição', allUnique(backend) && backend.every((seq, index) => index === 0 || seq > backend[index - 1]))
    await openConsole('Ember')
    await sleep(SETTLE_MS)
    const store = await storeSeqs('ember')
    check(`20: o front também limita a ${BUFFER_LINES} e é igual ao backend`, store.length === BUFFER_LINES && JSON.stringify(store) === JSON.stringify(backend), store.length)
    check('20: o painel desenha as 500 linhas e a última é "done"', (await evaluate(`${PANEL_ITEMS}.length`)) === BUFFER_LINES && (await evaluate(PANEL_KINDS)).at(-1) === 'done')
    await closeAllPanels()
  },

  // O runner define ANTHROPIC_API_KEY (e as outras credenciais de API) no ambiente do app: a CLI nunca pode recebê-las.
  async 21() {
    resetFake()
    writeFileSync(FAKE_LOG, '')
    await closeAllPanels()
    await runTurn('@ember trabalhe 1s')
    const calls = readFileSync(FAKE_LOG, 'utf8').trim().split('\n').filter(Boolean).map((line) => JSON.parse(line))
    check('21: a CLI falsa foi chamada ao menos uma vez com o ambiente registrado', calls.length > 0 && calls.every((call) => call.env !== undefined), calls.length)
    check('21: ANTHROPIC_API_KEY do ambiente do app nunca chega à CLI', calls.every((call) => call.env.apiKey === false), calls.map((call) => call.env.apiKey))
    check('21: ANTHROPIC_AUTH_TOKEN também não chega', calls.every((call) => call.env.authToken === false), calls.map((call) => call.env.authToken))
    check('21: CLAUDE_CODE_OAUTH_TOKEN (assinatura) continua chegando à CLI', calls.every((call) => call.env.oauthToken === FAKE_OAUTH_TOKEN), calls.map((call) => call.env.oauthToken))
    check('21: ANTHROPIC_BASE_URL (rota) continua chegando à CLI', calls.every((call) => call.env.baseUrl === FAKE_BASE_URL), calls.map((call) => call.env.baseUrl))
  },
}

const RUN = {
  async fake() {
    resetFake()
    await selectBaseProject(evaluate)
    await composer.installRequestLog()
    for (const number of Object.keys(SCENARIO).map(Number)) {
      if (SELECTED !== null && !SELECTED.includes(number)) continue
      console.log(`== cenário ${number}`)
      try {
        await SCENARIO[number]()
      } catch (error) {
        check(`${number}: erro de execução`, false, String(error.stack ?? error))
      }
    }
    await screenshot('99-final.png')
    const errors = await composer.errors()
    check('nenhum erro de JS na página ao longo do roteiro', errors.length === 0, errors)
  },
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') return resetDataDir()
  const step = RUN[PHASE]
  if (step === undefined) throw new Error(`fase desconhecida: ${PHASE}`)
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await step()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
