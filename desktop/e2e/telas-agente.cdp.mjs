// E2E 3T das telas por agente na conversa. Uso (via telas-agente-rodar.sh): node e2e/telas-agente.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real com o CLI falso. Verifica por texto, aria-label, aria-pressed e contagem; nunca por cor ou estilo.
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createComposer } from './composer-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-telas-agente'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2etela'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const ALL_LABEL = '#geral'
const ALL_BUTTON = 'Abrir canal #geral'
const OPEN_PREFIX = 'Abrir conversa de '
const EMPTY_TEXT = 'Peça a primeira na barra de ação.'
const WORK_SECONDS = 6
const FILL_MESSAGES = 60
const AT_END_TOLERANCE_PX = 8
const UI_TIMEOUT_MS = 6000
const PERMISSION_TIMEOUT_MS = 15000
const TURN_TIMEOUT_MS = 60000
const SETTLE_MS = 500
const DELEGATION_REQUEST = 'peça ao vexa: resuma o projeto'
const QUEUED_TEXT = 'fila-e2e'
const ERROR_TEXT = 'erro E2E da tela'
const PROJECT_SYMBOL = 'folder'
const SECOND_PROJECT = 'Outro projeto E2E'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-telas-agente.md',
  title: 'Telas por agente na conversa (3T)',
  scriptName: 'telas-agente.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/telas-agente-rodar.sh fake',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const composer = createComposer(cdp)

const TEAM = STORE('team')
const FEED = STORE('feed')
const PROJECTS = STORE('projects')
const TIMELINE = `document.querySelector('section > ol')`
const SCROLLER = `document.querySelector('section.overflow-y-auto')`
const ASIDE_BUTTON = (label) => `[...document.querySelectorAll('aside button')].find((button) => button.getAttribute('aria-label') === ${JSON.stringify(label)})`
const PERMISSION_ROOT = `document.querySelector('[data-testid="permission-card"], [data-testid="permission-inline"]')`
const THINKING_CARD = (name) => `document.querySelector('[role="status"][aria-label="${name} está pensando"]')`
const LIMPAR_BUTTON = `[...document.querySelectorAll('section header button')].find((button) => button.textContent.trim() === 'Limpar')`

const resetFake = (config = {}) => {
  mkdirSync(join(OUT_DIR, 'fake'), { recursive: true })
  writeFileSync(FAKE_CONFIG, JSON.stringify(config))
}
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(`Boolean(${expression})`)) ? true : null), timeout)
const waitIdle = async () => {
  const idle = () => evaluate(`Object.values(${TEAM}.states).every((state) => state === 'idle')`)
  await waitUntil(async () => ((await idle()) ? true : null), TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS * 3)
  await waitUntil(async () => ((await idle()) ? true : null), TURN_TIMEOUT_MS)
}
const screenshot = async (name) => {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}

// Com a barra recolhida o campo nem está montado: o mouse entra pela pílula e só então o composer o encontra.
async function wakeBar() {
  const point = await evaluate(`(() => { const box = document.querySelector('form').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await waitFor(`document.querySelector('form input[role="combobox"]')`)
}

async function openScreen(name) {
  await clickElement(ASIDE_BUTTON(name === ALL_LABEL ? ALL_BUTTON : OPEN_PREFIX + name))
  await sleep(SETTLE_MS)
}

// Estado da tela aberta lido só do DOM: autores, balões do usuário, grupos, avisos, resultados de permissão e erros.
const readScreen = () =>
  evaluate(`(() => {
    const root = ${TIMELINE}
    const text = (nodes) => [...nodes].map((node) => node.textContent.replace(/\\s+/g, ' ').trim())
    const all = [...document.querySelectorAll('aside button[aria-pressed]')]
    return {
      label: document.querySelector('[data-testid="conversation-screen"]')?.textContent.trim() ?? null,
      pressed: all.filter((button) => button.getAttribute('aria-pressed') === 'true').map((button) => button.getAttribute('aria-label')),
      pressedCount: all.length,
      authors: text(root?.querySelectorAll('header span.font-semibold') ?? []),
      userBubbles: root?.querySelectorAll('div.justify-end').length ?? 0,
      groups: text(root?.querySelectorAll('details > summary') ?? []),
      notices: text(root?.querySelectorAll('p.text-caption.text-muted:not([data-testid])') ?? []),
      results: text(root?.querySelectorAll('[data-testid="permission-result"]') ?? []),
      errors: text(root?.querySelectorAll('div.border-danger') ?? []),
      body: root?.textContent.replace(/\\s+/g, ' ') ?? '',
      page: document.body.innerText,
    }
  })()`)

const screenOf = () => evaluate(`${FEED}.screen`)
const feedMessages = () => evaluate(`${FEED}.feed.filter((entry) => entry.type === 'message').map((entry) => ({ from: entry.from, to: entry.to }))`)
const only = (list, value) => list.length === 1 && list[0] === value

// O destinatário vai em `to`: o texto com "@ember" chegaria ao CLI falso com o prefixo e não casaria com os comandos dele.
const submitWithoutWaiting = (text, to) => evaluate(`void ${TEAM}.send(${JSON.stringify(text)}, ${JSON.stringify(to)})`)

async function ask(text, to) {
  await submitWithoutWaiting(text, to)
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`, UI_TIMEOUT_MS)
  await waitIdle()
}

async function injectMessages(entries) {
  await evaluate(`(() => {
    const feed = ${FEED}
    for (const [from, to, text] of ${JSON.stringify(entries)}) feed.feed.push({ type: 'message', from, to, text, time: Date.now(), projectId: null })
  })()`)
  await sleep(SETTLE_MS)
}

const atEnd = () => evaluate(`(() => { const s = ${SCROLLER}; return s.scrollHeight - s.scrollTop - s.clientHeight })()`)

const RUN = {
  async fake() {
    resetFake()
    const base = await selectBaseProject(evaluate)
    await sleep(SETTLE_MS)

    // (1) padrão
    let view = await readScreen()
    check('1: ao abrir, o rótulo da tela é "#geral"', view.label === ALL_LABEL, view.label)
    check('1: só "Abrir canal #geral" está pressionado (um botão, nenhum agente)', only(view.pressed, ALL_BUTTON), view.pressed)
    const mentionButtons = await evaluate(`document.querySelectorAll('aside button[aria-label^="Mencionar "]').length`)
    check('1: "#geral" + um botão por agente têm aria-pressed', mentionButtons >= 4 && view.pressedCount === mentionButtons + 1, { mentionButtons, pressedCount: view.pressedCount })

    // (2) delegação: Ember → Vexa
    await ask(DELEGATION_REQUEST, 'ember')
    const arrows = (await feedMessages()).map((message) => `${message.from}>${message.to}`)
    check('2: o feed real tem user>ember, ember>vexa, vexa>ember e ember>user', ['user>ember', 'ember>vexa', 'vexa>ember', 'ember>user'].every((arrow) => arrows.includes(arrow)), arrows)
    await openScreen('Vexa')
    view = await readScreen()
    check('2: tela do Vexa: rótulo "Vexa" e só o botão do Vexa pressionado', view.label === 'Vexa' && only(view.pressed, `${OPEN_PREFIX}Vexa`), { label: view.label, pressed: view.pressed })
    check('2: tela do Vexa mostra "Ember → Vexa" e "Vexa → Ember"', view.authors.includes('Ember → Vexa') && view.authors.includes('Vexa → Ember'), view.authors)
    check('2: tela do Vexa não mostra o pedido do usuário à Ember (nenhum balão do usuário)', view.userBubbles === 0 && !view.body.includes(DELEGATION_REQUEST), { bubbles: view.userBubbles })
    check('2: tela do Vexa não mostra a resposta da Ember ao usuário (autor "Ember" sozinho)', !view.authors.includes('Ember'), view.authors)
    check('2: tela do Vexa tem exatamente 2 mensagens, no mesmo grupo "Ember ↔ Vexa"', view.authors.length === 2 && view.groups.length === 1 && view.groups[0].startsWith('Ember ↔ Vexa'), { authors: view.authors, groups: view.groups })

    // (3) tela da Ember
    await openScreen('Ember')
    view = await readScreen()
    check('3: tela da Ember mostra o pedido do usuário, Ember → Vexa, Vexa → Ember e a resposta da Ember', view.userBubbles === 1 && view.authors.includes('Ember → Vexa') && view.authors.includes('Vexa → Ember') && view.authors.includes('Ember'), { bubbles: view.userBubbles, authors: view.authors })

    // (4) tela vazia
    await openScreen('Kairo')
    view = await readScreen()
    check('4: tela da Kairo vazia: "Nenhuma mensagem com Kairo ainda." e a dica da barra de ação', view.page.includes('Nenhuma mensagem com Kairo ainda.') && view.page.includes(EMPTY_TEXT), view.page.slice(0, 300))
    check('4: tela da Kairo não lista autores nem balões', view.authors.length === 0 && view.userBubbles === 0, { authors: view.authors, bubbles: view.userBubbles })
    check('4: o feed real continua com mensagens (o vazio é só da tela)', (await feedMessages()).length > 0)

    // (5) avisos e erros só em "#geral"
    await evaluate(`${FEED}.togglePause('vexa')`)
    await waitUntil(async () => ((await evaluate(`${FEED}.feed.some((entry) => entry.type === 'notice' && entry.text === 'Vexa pausado')`)) ? true : null), UI_TIMEOUT_MS)
    await evaluate(`${FEED}.feed.push({ type: 'error', message: ${JSON.stringify(ERROR_TEXT)} })`)
    await sleep(SETTLE_MS)
    for (const name of ['Vexa', 'Ember', 'Kairo']) {
      await openScreen(name)
      view = await readScreen()
      check(`5: tela de ${name} não mostra o aviso "Vexa pausado" nem o erro`, view.notices.length === 0 && view.errors.length === 0 && !view.body.includes('Vexa pausado') && !view.body.includes(ERROR_TEXT), { notices: view.notices, errors: view.errors })
    }
    await openScreen(ALL_LABEL)
    view = await readScreen()
    check('5: "#geral" mostra o aviso "Vexa pausado" e o erro', view.notices.includes('Vexa pausado') && view.errors.length === 1 && view.errors[0].includes(ERROR_TEXT), { notices: view.notices, errors: view.errors })
    await evaluate(`${FEED}.togglePause('vexa')`)
    await waitUntil(async () => ((await evaluate(`${FEED}.feed.some((entry) => entry.type === 'notice' && entry.text === 'Vexa retomado')`)) ? true : null), UI_TIMEOUT_MS)
    await openScreen('Vexa')
    view = await readScreen()
    check('5: o aviso "Vexa retomado" também não aparece na tela do próprio Vexa', !view.body.includes('Vexa retomado') && view.notices.length === 0, view.notices)
    await openScreen(ALL_LABEL)
    view = await readScreen()
    check('5: "#geral" mostra "Vexa retomado"', view.notices.includes('Vexa retomado'), view.notices)

    // (6) permissão negada: o pedido aparece em qualquer tela; o resultado só na do agente
    await submitWithoutWaiting('rode git push', 'ember')
    check('6: a permissão de "git push" chegou', (await waitFor(PERMISSION_ROOT, PERMISSION_TIMEOUT_MS)) === true)
    for (const name of ['Vexa', 'Kairo', 'Ember', ALL_LABEL]) {
      await openScreen(name)
      const shown = await evaluate(`(() => { const root = ${PERMISSION_ROOT}; return root === null ? null : root.textContent.replace(/\\s+/g, ' ') })()`)
      check(`6: com a tela "${name}" aberta, o pedido de permissão "git push" segue visível`, shown !== null && shown.includes('git push'), shown)
    }
    await evaluate(`[...${PERMISSION_ROOT}.querySelectorAll('button')].find((button) => button.textContent.trim().startsWith('Negar'))?.click()`)
    await waitIdle()
    await openScreen('Ember')
    view = await readScreen()
    check('6: tela da Ember mostra 1 resultado "✕ Negado: git push"', view.results.length === 1 && view.results[0].includes('✕ Negado:') && view.results[0].includes('git push'), view.results)
    await openScreen('Vexa')
    view = await readScreen()
    check('6: tela do Vexa não mostra o resultado da permissão da Ember', view.results.length === 0, view.results)
    await openScreen(ALL_LABEL)
    view = await readScreen()
    check('6: "#geral" mostra o resultado da permissão', view.results.length === 1, view.results)

    // (7) "pensando" e fila em qualquer tela, com a tela do Vexa aberta
    await openScreen('Vexa')
    await submitWithoutWaiting(`trabalhe ${WORK_SECONDS}s`, 'ember')
    const thinking = await waitFor(THINKING_CARD('Ember'), UI_TIMEOUT_MS * 2)
    check('7: tela do Vexa aberta: "Ember está pensando" visível', thinking === true)
    await submitWithoutWaiting(QUEUED_TEXT, 'ember')
    await waitFor(`${STORE('requests')}.queue.length === 1`, UI_TIMEOUT_MS)
    const queuedHere = `[...document.querySelectorAll('div.opacity-60')].some((node) => node.textContent.includes('fila-e2e'))`
    check('7: tela do Vexa aberta: a "Fila de Vexa" não mostra o pedido da Ember', (await evaluate(`document.querySelector('section[aria-label="Fila de Vexa"]') !== null && !(${queuedHere})`)) === true)
    await openScreen('Kairo')
    check('7: tela da Kairo aberta: "pensando" segue visível e a fila da Kairo não mostra o pedido da Ember', (await evaluate(`Boolean(${THINKING_CARD('Ember')}) && !(${queuedHere})`)) === true)
    await openScreen('Ember')
    check('7: tela da Ember aberta: "Fila de Ember" mostra o pedido "fila-e2e"', (await waitFor(`document.querySelector('section[aria-label="Fila de Ember"]') && (${queuedHere})`, UI_TIMEOUT_MS)) === true)
    await screenshot('7-pensando-e-fila-na-tela-da-ember.png')
    await waitIdle()

    // (8) "Mencionar" não troca a tela
    await openScreen('Vexa')
    await wakeBar()
    await composer.clear()
    await clickElement(ASIDE_BUTTON('Mencionar Vexa'))
    await sleep(SETTLE_MS)
    await wakeBar()
    const field = await composer.field()
    view = await readScreen()
    check('8: "Mencionar Vexa" põe @Vexa no compositor', field.value.toLowerCase().includes('@vexa'), field)
    check('8: "Mencionar Vexa" não troca a tela (segue "Vexa", só o botão do Vexa pressionado)', view.label === 'Vexa' && only(view.pressed, `${OPEN_PREFIX}Vexa`), { label: view.label, pressed: view.pressed })
    await openScreen('Kairo')
    await wakeBar()
    await composer.clear()
    await clickElement(ASIDE_BUTTON(`${OPEN_PREFIX}Ember`))
    await sleep(SETTLE_MS)
    await wakeBar()
    check('8: clicar no cartão do agente abre a tela e não coloca menção no compositor', (await composer.field()).value === '' && (await readScreen()).label === 'Ember', await composer.field())

    // a tela aberta não volta sozinha ao chegar mensagem
    await openScreen('Vexa')
    const before = (await readScreen()).authors.length
    await ask('oi', 'vexa')
    view = await readScreen()
    check('8b: chegou mensagem do Vexa e a tela segue "Vexa"', view.label === 'Vexa' && only(view.pressed, `${OPEN_PREFIX}Vexa`), { label: view.label, pressed: view.pressed })
    check('8b: a nova mensagem aparece na tela do Vexa (balão do usuário + 1 autor a mais)', view.userBubbles === 1 && view.authors.length === before + 1, { before, authors: view.authors, bubbles: view.userBubbles })

    // (P4) filtro antes do agrupamento: grupo misto na tela da Kairo
    await composer.resetFeed()
    const sentry = await (async () => {
      await clickElement(ASIDE_BUTTON(`${OPEN_PREFIX}Sentry`))
      await sleep(SETTLE_MS)
      return (await screenOf()).agent
    })()
    await injectMessages([
      ['kairo', sentry, 'misto-1'],
      ['ember', 'vexa', 'misto-2'],
      ['kairo', 'ember', 'misto-3'],
    ])
    await openScreen(ALL_LABEL)
    view = await readScreen()
    check('P4: em "#geral", as 3 mensagens formam 1 grupo "3 mensagens" com Vexa no título', view.groups.length === 1 && view.groups[0].includes('3 mensagens') && view.groups[0].includes('Vexa'), view.groups)
    await openScreen('Kairo')
    view = await readScreen()
    check('P4: tela da Kairo: 1 grupo de 2 mensagens, sem Vexa no título e sem a mensagem alheia', view.groups.length === 1 && view.groups[0].includes('2 mensagens') && !view.groups[0].includes('Vexa') && view.body.includes('misto-1') && view.body.includes('misto-3') && !view.body.includes('misto-2'), { groups: view.groups, body: view.body.slice(0, 200) })
    await openScreen('Vexa')
    view = await readScreen()
    check('P4: tela do Vexa: só "misto-2", 1 grupo de 1 mensagem', view.groups.length === 1 && view.groups[0].includes('1 mensagem') && view.body.includes('misto-2') && !view.body.includes('misto-1'), { groups: view.groups })

    // a conversa segue o fim ao trocar de tela
    await composer.resetFeed()
    await injectMessages(Array.from({ length: FILL_MESSAGES }, (_, index) => ['user', 'vexa', `enchimento-${index}`]))
    await openScreen('Kairo')
    const emptyGap = await atEnd()
    await openScreen('Vexa')
    await sleep(SETTLE_MS)
    const vexaGap = await atEnd()
    const scrollable = await evaluate(`${SCROLLER}.scrollHeight > ${SCROLLER}.clientHeight * 2`)
    check('fim: tela do Vexa com 60 mensagens rola (conteúdo ≥ 2 telas)', scrollable === true)
    check(`fim: ao trocar da tela vazia da Kairo para a do Vexa, a conversa está no fim (distância ${vexaGap}px)`, vexaGap <= AT_END_TOLERANCE_PX && emptyGap <= AT_END_TOLERANCE_PX, { emptyGap, vexaGap })
    await openScreen(ALL_LABEL)
    await sleep(SETTLE_MS)
    check(`fim: ao trocar para "#geral", segue no fim (distância ${await atEnd()}px)`, (await atEnd()) <= AT_END_TOLERANCE_PX)

    // (10) "Limpar" só em "#geral"
    check('10: "Limpar" aparece em "#geral"', (await evaluate(`Boolean(${LIMPAR_BUTTON})`)) === true)
    await openScreen('Vexa')
    check('10: "Limpar" não aparece na tela do Vexa', (await evaluate(`Boolean(${LIMPAR_BUTTON})`)) === false)
    await openScreen(ALL_LABEL)
    await clickElement(LIMPAR_BUTTON)
    await sleep(SETTLE_MS)
    await clickElement(`[...document.querySelectorAll('button')].find((button) => button.textContent.trim() === 'Limpar conversa')`)
    const cleared = await waitFor(`${FEED}.feed.length === 0`, UI_TIMEOUT_MS * 2)
    check('10: "Limpar" em "#geral" apaga a conversa inteira do projeto (feed vazio)', cleared === true)

    // (9) trocar de projeto volta para "#geral", nos dois sentidos
    const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-telas-'))
    const created = await invoke('create_project', { input: { name: SECOND_PROJECT, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
    if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
    for (const [index, target] of [created.ok, base, created.ok].entries()) {
      await openScreen(index === 0 ? 'Vexa' : 'Ember')
      const opened = await readScreen()
      const selected = await invoke('select_project', { id: target.id })
      if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
      await evaluate(`${PROJECTS}.load()`)
      const back = await waitFor(`${FEED}.screen.kind === 'channel' && ${FEED}.screen.channel === 'geral'`, UI_TIMEOUT_MS)
      await sleep(SETTLE_MS)
      view = await readScreen()
      check(`9: trocar de projeto (${index + 1}) com a tela "${opened.label}" aberta volta para "#geral"`, back === true && opened.label !== ALL_LABEL && view.label === ALL_LABEL && only(view.pressed, ALL_BUTTON), { antes: opened.label, depois: view.label, pressed: view.pressed })
    }
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
