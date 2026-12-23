// E2E 32T da página Conversas. Uso (via conversas-rodar.sh): node e2e/conversas.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real com o CLI falso. Verifica por texto, aria-label, estado (disabled, classes de largura) e medidas de posição; nunca por cor.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil, BASE_PROJECT_NAME } from './cdp-comum.mjs'
import { createComposer } from './composer-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-conversas'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2econv'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const SUBTITLE = 'Cada agente tem a sua conversa: o que ele disse, o que rodou no terminal e o que vem na fila dele.'
const EMPTY_TITLE = 'Nenhuma mensagem ainda.'
const TABS_LABEL = 'Abas da conversa'
const TEAM_QUEUE = 'Fila do time'
const EMPTY_QUEUE = 'Nada na fila.'
const COLLAPSED_QUEUE_PX = 144
const WIDTH_TOLERANCE_PX = 4
const MIN_EXPANDED_GAP_PX = 100
const CENTER_TOLERANCE_PX = 6
const BAR_RESERVED_PX = 150
const FILL_MESSAGES = 60
const WORK_SECONDS = 6
const UI_TIMEOUT_MS = 6000
const COLLAPSE_TIMEOUT_MS = 6000
const TURN_TIMEOUT_MS = 60000
const SETTLE_MS = 500
const DRAFT_TEXT = 'rascunho-e2e'
const VIEWPORT_HEIGHT = 800
const WIDE_WIDTH = 1280
const BREAKPOINT_BELOW_WIDTH = 1023
const PHONE_WIDTH = 390
const QUEUED_TEXTS = ['fila-um', 'fila-dois']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-conversas.md',
  title: 'Página Conversas (32T)',
  scriptName: 'conversas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/conversas-rodar.sh fake',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, clickElement, waitForAppMount } = cdp
const composer = createComposer(cdp)

const TEAM = STORE('team')
const FEED = STORE('feed')
const PILL = `document.querySelector('form')`
const QUEUE_PANEL = `document.querySelector('section[aria-label^="Fila"]')`
const TERMINAL_SECTION = (name) => `document.querySelector('section[aria-label="Terminal de ${name}"]')`
const TAB_BUTTON = (label) => `[...document.querySelectorAll('[role="tablist"] [role="tab"]')].find((tab) => tab.textContent.trim() === ${JSON.stringify(label)})`
const selectedTab = () => evaluate(`[...document.querySelectorAll('[role="tablist"] [role="tab"]')].find((tab) => tab.getAttribute('aria-selected') === 'true')?.textContent.trim() ?? null`)
const ASIDE_BUTTON = (label) => `[...document.querySelectorAll('aside button')].find((button) => button.getAttribute('aria-label') === ${JSON.stringify(label)})`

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
const screenshot = async (name) => {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}
const openScreen = async (name) => {
  await clickElement(ASIDE_BUTTON(`Abrir conversa de ${name}`))
  await sleep(SETTLE_MS)
}
const openGeneral = async () => {
  await clickElement(ASIDE_BUTTON('Abrir canal #geral'))
  await sleep(SETTLE_MS)
}
const TABS = `document.querySelector('[role="tablist"][aria-label="${TABS_LABEL}"]')`
const tabsView = () =>
  evaluate(`(() => {
    const list = ${TABS}
    if (list === null) return null
    return [...list.querySelectorAll('[role="tab"]')].map((tab) => ({ label: tab.textContent.trim(), selected: tab.getAttribute('aria-selected'), ariaDisabled: tab.getAttribute('aria-disabled') }))
  })()`)
const clickTab = (label) =>
  clickElement(`[...${TABS}.querySelectorAll('[role="tab"]')].find((tab) => tab.textContent.trim() === ${JSON.stringify(label)})`)
const horizontalOverflow = () =>
  evaluate(`({ page: document.documentElement.scrollWidth - innerWidth, main: document.querySelector('main').scrollWidth - document.querySelector('main').clientWidth })`)
const setViewport = (width) => send('Emulation.setDeviceMetricsOverride', { width, height: VIEWPORT_HEIGHT, deviceScaleFactor: 1, mobile: false })

const queueView = () =>
  evaluate(`(() => {
    const panel = ${QUEUE_PANEL}
    if (panel === null) return null
    const box = panel.getBoundingClientRect()
    return {
      title: panel.getAttribute('aria-label'),
      heading: panel.querySelector('h2')?.textContent.trim() ?? null,
      width: Math.round(box.width),
      items: [...panel.querySelectorAll('ol > li')].map((li) => li.textContent.replace(/\\s+/g, ' ').trim()),
      empty: panel.textContent.includes(${JSON.stringify(EMPTY_QUEUE)}),
    }
  })()`)
const queuedAnywhere = (text) =>
  evaluate(`[...document.querySelectorAll('div.opacity-60')].filter((node) => node.textContent.includes(${JSON.stringify(text)})).length`)
const pillState = () => evaluate(`(() => { const c = ${PILL}.classList; return { compact: c.contains('w-fit'), expanded: c.contains('w-full') } })()`)
const pageScrolls = () => evaluate(`document.documentElement.scrollHeight - document.documentElement.clientHeight`)

const RUN = {
  async fake() {
    resetFake()
    await selectBaseProject(evaluate)
    await sleep(SETTLE_MS)

    // (1) cabeçalho da página e controles sem fonte real
    const head = await evaluate(`(() => ({
      h1: document.querySelector('main h1')?.textContent.trim() ?? null,
      subtitle: document.querySelector('main h1 + p')?.textContent.trim() ?? null,
      context: document.querySelector('main header span')?.textContent.trim() ?? null,
      search: (() => { const input = document.querySelector('input[aria-label="Buscar conversas"]'); return input === null ? null : { disabled: input.disabled } })(),
    }))()`)
    check('1: título "Conversas", subtítulo do protótipo e nome do projeto no contexto', head.h1 === 'Conversas' && head.subtitle === SUBTITLE && head.context === BASE_PROJECT_NAME, head)
    check('1: busca "Buscar conversas" visível e desabilitada', head.search?.disabled === true, head.search)
    const tabs = await tabsView()
    check('1: abas "Conversa" (selecionada) e "Terminal" (habilitada, não selecionada) no role=tablist', tabs?.[0]?.label === 'Conversa' && tabs[0].selected === 'true' && tabs[1]?.label === 'Terminal' && tabs[1].selected === 'false' && tabs[1].ariaDisabled === null, tabs)
    check('1: o grupo antigo "Filtrar conversa" não existe mais', (await evaluate(`document.querySelector('[aria-label="Filtrar conversa"]') === null`)) === true)
    check('1: a página inteira não rola (alturas iguais)', (await pageScrolls()) <= 1, await pageScrolls())

    // (2) estado vazio centralizado no corpo do painel central
    const empty = await evaluate(`(() => {
      const title = [...document.querySelectorAll('*')].find((node) => node.children.length === 0 && node.textContent.trim() === ${JSON.stringify(EMPTY_TITLE)})
      const root = title?.closest('.m-auto')
      const body = root?.parentElement
      if (!root || !body) return null
      const a = root.getBoundingClientRect()
      const b = body.getBoundingClientRect()
      return { dx: Math.round(Math.abs((a.left + a.right) / 2 - (b.left + b.right) / 2)), dy: Math.round(Math.abs((a.top + a.bottom) / 2 - (b.top + b.bottom) / 2)) }
    })()`)
    check(`2: "Nenhuma mensagem ainda." centralizado no corpo (±${CENTER_TOLERANCE_PX}px nos dois eixos)`, empty !== null && empty.dx <= CENTER_TOLERANCE_PX && empty.dy <= CENTER_TOLERANCE_PX, empty)
    // Com o feed vazio, o painel mostra "Nenhuma mensagem ainda."; a tela vazia do agente só aparece com mensagens que não o envolvem.
    await evaluate(`${FEED}.feed.push({ type: 'message', from: 'user', to: 'vexa', text: 'so-vexa', time: Date.now(), projectId: null })`)
    await openScreen('Kairo')
    const screenEmpty = await evaluate(`(() => {
      const title = [...document.querySelectorAll('*')].find((node) => node.children.length === 0 && node.textContent.trim() === 'Nenhuma mensagem com Kairo ainda.')
      return title === undefined ? null : { centered: Boolean(title.closest('.m-auto')) }
    })()`)
    check('2: a tela vazia do agente também usa o estado vazio centralizado', screenEmpty?.centered === true, screenEmpty)
    await openGeneral()

    // (3) coluna 3 minimizada sem fila
    let queue = await queueView()
    check('3: em #geral a coluna 3 é "Fila do time", vazia: "Nada na fila."', queue?.title === TEAM_QUEUE && queue.heading === TEAM_QUEUE && queue.empty && queue.items.length === 0, queue)
    check(`3: sem fila a coluna 3 está minimizada (${COLLAPSED_QUEUE_PX}px ±${WIDTH_TOLERANCE_PX})`, queue !== null && Math.abs(queue.width - COLLAPSED_QUEUE_PX) <= WIDTH_TOLERANCE_PX, queue?.width)
    await openScreen('Vexa')
    queue = await queueView()
    check('3: na tela do Vexa a coluna 3 vira "Fila de Vexa"', queue?.title === 'Fila de Vexa' && queue.heading === 'Fila de Vexa', queue)

    // (4) fila real na coluna 3 (Ember trabalhando, dois pedidos na fila)
    await submit(`trabalhe ${WORK_SECONDS}s`, 'ember')
    await waitFor(`Boolean(document.querySelector('[role="status"][aria-label="Ember está pensando"]'))`, UI_TIMEOUT_MS * 2)
    for (const text of QUEUED_TEXTS) await submit(text, 'ember')
    await waitUntil(async () => ((await evaluate(`${STORE('requests')}.queue.length`)) === QUEUED_TEXTS.length ? true : null), UI_TIMEOUT_MS)
    await openGeneral()
    queue = await queueView()
    check('4: #geral: "Fila do time" mostra os 2 pedidos reais, em ordem', queue?.title === TEAM_QUEUE && queue.items.length === 2 && queue.items[0].includes(QUEUED_TEXTS[0]) && queue.items[1].includes(QUEUED_TEXTS[1]), queue)
    check(`4: com fila a coluna 3 expande (largura ≥ ${COLLAPSED_QUEUE_PX + MIN_EXPANDED_GAP_PX}px)`, queue !== null && queue.width >= COLLAPSED_QUEUE_PX + MIN_EXPANDED_GAP_PX, queue?.width)
    check('4: cada pedido da fila aparece 1 vez na página (não duplica no corpo da conversa)', (await queuedAnywhere(QUEUED_TEXTS[0])) === 1 && (await queuedAnywhere(QUEUED_TEXTS[1])) === 1, [await queuedAnywhere(QUEUED_TEXTS[0]), await queuedAnywhere(QUEUED_TEXTS[1])])
    await openScreen('Ember')
    queue = await queueView()
    check('4: tela da Ember: "Fila de Ember" com os 2 pedidos', queue?.title === 'Fila de Ember' && queue.items.length === 2, queue)
    await openScreen('Vexa')
    queue = await queueView()
    check('4: tela do Vexa: "Fila de Vexa" sem pedidos, "Nada na fila." e minimizada', queue?.title === 'Fila de Vexa' && queue.items.length === 0 && queue.empty && Math.abs(queue.width - COLLAPSED_QUEUE_PX) <= WIDTH_TOLERANCE_PX, queue)
    await openScreen('Ember')
    await screenshot('4-fila-da-ember.png')
    // controles do QueuedEntry funcionam na coluna 3: "Remover" tira o segundo pedido
    await clickElement(`[...${QUEUE_PANEL}.querySelectorAll('ol > li')].find((li) => li.textContent.includes(${JSON.stringify(QUEUED_TEXTS[1])}))?.querySelector('button:last-of-type')`)
    await sleep(SETTLE_MS)
    queue = await queueView()
    check('4: "Remover" na coluna 3 tira só o segundo pedido da fila', queue?.items.length === 1 && queue.items[0].includes(QUEUED_TEXTS[0]) && (await queuedAnywhere(QUEUED_TEXTS[1])) === 0, queue)
    await waitIdle()
    queue = await queueView()
    check('4: terminada a fila, a coluna 3 volta a "Nada na fila." minimizada', queue?.items.length === 0 && queue.empty && Math.abs(queue.width - COLLAPSED_QUEUE_PX) <= WIDTH_TOLERANCE_PX, queue)

    // (5) o ícone de terminal abre a aba Terminal; a coluna 3 (fila) continua
    await openGeneral()
    const openedConsole = await waitFor(ASIDE_BUTTON('Console de Ember'), UI_TIMEOUT_MS)
    check('5: depois do turno, "Console de Ember" existe na lista', openedConsole === true)
    await clickElement(ASIDE_BUTTON('Console de Ember'))
    await waitFor(TERMINAL_SECTION('Ember'))
    check('5: o ícone de terminal abre a aba Terminal da Ember, sem painel lateral', (await selectedTab()) === 'Terminal' && (await evaluate(`document.querySelector('aside[aria-label^="Console de "]') === null`)) === true, await selectedTab())
    queue = await queueView()
    check('5: terminal aberto: a coluna 3 (fila) continua visível', queue !== null && queue.title === 'Fila de Ember', queue)
    check('5: terminal aberto: a página não rola e a conversa segue visível', (await pageScrolls()) <= 1 && (await evaluate(`document.querySelector('[data-testid="conversation-screen"]') !== null`)) === true, await pageScrolls())
    await screenshot('5-terminal-aberto.png')
    await clickElement(TAB_BUTTON('Conversa'))
    await sleep(SETTLE_MS)
    check('5: voltando à aba Conversa o terminal some e a fila continua', (await selectedTab()) === 'Conversa' && (await evaluate(`${TERMINAL_SECTION('Ember')} === null`)) === true && (await queueView()) !== null, await selectedTab())
    await openGeneral()

    // (6) a barra de ação fica expandida enquanto o campo tem texto
    // Com a barra compacta o campo nem existe: limpar só se ele estiver montado.
    const fieldMounted = await evaluate(`Boolean(document.querySelector('form input[role="combobox"]'))`)
    if (fieldMounted) await composer.clear()
    await evaluate(`document.activeElement?.blur()`)
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
    await sleep(SETTLE_MS * 2)
    let pill = await pillState()
    const evidence = await evaluate(`({ fieldMounted: ${JSON.stringify(fieldMounted)}, active: document.activeElement?.tagName, hover: ${PILL}.matches(':hover'), focusWithin: ${PILL}.matches(':focus-within'), value: ${PILL}.querySelector('input[role="combobox"]')?.value ?? null, openControls: [...${PILL}.querySelectorAll('[aria-expanded="true"]')].length, flags: (() => { let component = ${PILL}.__vueParentComponent; while (component && !('hovered' in (component.setupState ?? {}))) component = component.parent; const state = component?.setupState; return state ? Object.fromEntries(['hovered', 'focusWithin', 'menuOpen', 'actionMenuOpen', 'queueOpen', 'draft', 'interacting', 'expanded'].map((name) => [name, state[name] ?? null])) : null })() })`)
    check('6: sem texto e sem interação, a barra está compacta', pill.compact === true && pill.expanded === false, { pill, evidence })
    // Compacta, a barra não monta o campo: o mouse entra pela pílula e só então o composer acha o campo.
    const compactBox = await evaluate(`(() => { const b = ${PILL}.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: compactBox.x, y: compactBox.y })
    await waitFor(`document.querySelector('form input[role="combobox"]')`)
    await composer.focus()
    await composer.type(DRAFT_TEXT)
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
    await evaluate(`document.activeElement?.blur()`)
    await sleep(SETTLE_MS * 3)
    pill = await pillState()
    check('6: com texto no campo, sem mouse nem foco, a barra continua expandida', pill.expanded === true && (await evaluate(`${PILL}.querySelector('input[role="combobox"]').value`)) === DRAFT_TEXT, pill)
    await composer.clear()
    const collapsed = await waitUntil(async () => ((await pillState()).compact ? true : null), COLLAPSE_TIMEOUT_MS)
    check('6: apagando o texto (campo vazio), a barra recolhe', collapsed === true, await pillState())

    // (7) conteúdo longo: o corpo rola por dentro e a página não rola
    await evaluate(`(() => { const feed = ${FEED}; for (let i = 0; i < ${FILL_MESSAGES}; i += 1) feed.feed.push({ type: 'message', from: 'user', to: 'vexa', text: 'enchimento-' + i, time: Date.now(), projectId: null }) })()`)
    await sleep(SETTLE_MS)
    const layout = await evaluate(`(() => {
      const body = document.querySelector('[data-testid="conversation-screen"]').closest('section').querySelector('section.overflow-y-auto')
      const panel = body.parentElement.getBoundingClientRect()
      return { bodyScrolls: body.scrollHeight > body.clientHeight, panelBottom: Math.round(panel.bottom), limit: window.innerHeight - ${BAR_RESERVED_PX} + 4, atEnd: body.scrollHeight - body.scrollTop - body.clientHeight }
    })()`)
    check('7: com 60 mensagens, o corpo do painel rola por dentro e termina no fim', layout.bodyScrolls === true && layout.atEnd <= 8, layout)
    check('7: o painel central não invade a área da barra de ação (150 px) e a página não rola', layout.panelBottom <= layout.limit && (await pageScrolls()) <= 1, { ...layout, pageScroll: await pageScrolls() })

    // (8) responsividade: fila lateral em 1280, aba Fila abaixo de 1024, sem rolagem horizontal em 390
    await setViewport(WIDE_WIDTH)
    await sleep(SETTLE_MS)
    queue = await queueView()
    check(`8: em ${WIDE_WIDTH}px a fila lateral está visível e não há aba "Fila"`, queue?.title === TEAM_QUEUE && queue.width > 0 && !(await tabsView()).some((tab) => tab.label === 'Fila'), { queue, tabs: await tabsView() })
    check(`8: em ${WIDE_WIDTH}px não há rolagem horizontal`, Object.values(await horizontalOverflow()).every((overflow) => overflow <= 0), await horizontalOverflow())
    await screenshot('8-1280.png')

    await setViewport(BREAKPOINT_BELOW_WIDTH)
    await sleep(SETTLE_MS)
    check(`8: em ${BREAKPOINT_BELOW_WIDTH}px a coluna de fila some e a aba "Fila" aparece`, (await queueView()) === null && (await tabsView()).some((tab) => tab.label === 'Fila'), await tabsView())
    await clickTab('Fila')
    await sleep(SETTLE_MS)
    queue = await queueView()
    const filaTab = (await tabsView()).find((tab) => tab.label === 'Fila')
    check(`8: em ${BREAKPOINT_BELOW_WIDTH}px a aba "Fila" fica selecionada e mostra "Fila do time" com "Nada na fila."`, filaTab?.selected === 'true' && queue?.title === TEAM_QUEUE && queue.empty, { filaTab, queue })
    await screenshot('8-1023-fila.png')
    await clickTab('Conversa')
    await sleep(SETTLE_MS)
    check(`8: voltando à aba "Conversa" a fila em aba some`, (await queueView()) === null && (await tabsView())[0].selected === 'true', await tabsView())

    await setViewport(PHONE_WIDTH)
    await sleep(SETTLE_MS)
    check(`8: em ${PHONE_WIDTH}px não há rolagem horizontal (página e main)`, Object.values(await horizontalOverflow()).every((overflow) => overflow <= 0), await horizontalOverflow())
    await clickTab('Fila')
    await sleep(SETTLE_MS)
    check(`8: em ${PHONE_WIDTH}px a aba "Fila" aberta também não gera rolagem horizontal`, Object.values(await horizontalOverflow()).every((overflow) => overflow <= 0), await horizontalOverflow())
    await screenshot('8-390.png')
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
