import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const CDP_PORT = process.env.NAV_CDP_PORT ?? '9335'
const APP_URL = process.env.NAV_APP_URL ?? 'http://localhost:4184/'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-navegacao'
const VIEWPORT = { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false }
const SETTLE_MS = 300
const RELOAD_SETTLE_MS = 800
const READY_TIMEOUT_MS = 15000
const READY_POLL_MS = 200
const UNBUILT_TEXT = 'Página ainda sem tela no app.'
const KEY_TAB = { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 }
const KEY_ESCAPE = { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 }
const KEY_ENTER = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, text: '\r' }
const KEY_SPACE = { key: ' ', code: 'Space', windowsVirtualKeyCode: 32, nativeVirtualKeyCode: 32, text: ' ' }
const TAB_PRESSES = 40
const DRAFT_TEXT = 'rascunho em andamento'

// Rótulos vindos de railNav.ts (PAGE_LABELS) e dos aria-label do trilho (AppRail.vue).
const LABEL = {
  logo: 'Vokia, início',
  projetos: 'Projetos',
  agentes: 'Agentes e camadas',
  estatisticas: 'Estatísticas',
  skills: 'Skills',
  mapa: 'Mapa do time',
  backlog: 'Backlog e planos',
  conversas: 'Conversas',
  plano: 'Plano',
  canvas: 'Artefatos',
  diff: 'Diff e revisão',
  memoria: 'Memória e grafo',
  config: 'Configurações',
  switch: 'Trocar de projeto: loja-online',
  novoProjeto: 'Novo projeto',
  project1: 'loja-online · 5 trabalhando',
  project2: 'app-agenda · 2 trabalhando',
  project3: 'site-estudio · 2 trabalhando',
  toggle: 'Expandir menu',
}
const WORKSPACE_PAGES = ['projetos', 'agentes', 'estatisticas', 'skills']
const TOOL_PAGES = ['mapa', 'backlog', 'plano', 'canvas', 'diff', 'memoria']
const PAGE_TITLE = {
  projetos: 'Projetos',
  agentes: 'Agentes e camadas',
  estatisticas: 'Estatísticas',
  skills: 'Skills',
  mapa: 'Mapa do time',
  backlog: 'Backlog e planos',
  plano: 'Plano',
  canvas: 'Artefatos',
  diff: 'Diff e revisão',
  memoria: 'Memória e grafo',
  config: 'Configurações',
  onboarding: 'Onboarding',
  'novo-projeto': 'Novo projeto',
}

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
const observations = []
const runtimeErrors = []
let send

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
}

function observe(name, value) {
  observations.push({ name, value })
}

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page' && item.url === 'about:blank') ?? targets.find((item) => item.type === 'page')
  if (!target) {
    throw new Error(`nenhuma página no CDP ${DEBUG_LIST_URL} (suba o Edge com --remote-debugging-port=${CDP_PORT})`)
  }
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    if (message.method === 'Runtime.exceptionThrown') {
      runtimeErrors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text)
    }
    if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
      runtimeErrors.push(`console.error: ${message.params.args.map((arg) => arg.value ?? arg.description).join(' ')}`)
    }
  })
  return socket
}

function createClient(socket) {
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (waiter === undefined) {
      return
    }
    pending.delete(message.id)
    if (message.error) {
      waiter.reject(new Error(message.error.message))
    } else {
      waiter.resolve(message.result)
    }
  })
  return (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  }
  return result.value
}

// Cada função de página é serializada e roda dentro do WebView: não pode usar constantes do Node.
function pageRun(fn, ...args) {
  return evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)
}

async function pressKey(definition) {
  const { text, ...keyUp } = definition
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...definition })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...keyUp })
  await wait(SETTLE_MS)
}

async function clickLabel(label) {
  const rect = await pageRun(pageRectByLabel, label)
  if (rect === null) {
    throw new Error(`botão "${label}" não encontrado no trilho (modo atual: ${JSON.stringify(await state().then((item) => item.projectBlock))})`)
  }
  const mouse = { x: rect.cx, y: rect.cy, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

function pageRectByLabel(label) {
  const element = [...document.querySelectorAll('button[aria-label]')].find((item) => item.getAttribute('aria-label') === label)
  if (element === undefined) return null
  const box = element.getBoundingClientRect()
  return { cx: box.left + box.width / 2, cy: box.top + box.height / 2 }
}

function pageState() {
  const rail = document.querySelector('nav[aria-label="Workspace"]')?.parentElement ?? null
  const active = [...document.querySelectorAll('button[aria-current="page"]')].map((item) => item.getAttribute('aria-label'))
  const activeItem = document.querySelector('button[aria-current="page"]')
  const probe = document.createElement('div')
  probe.className = 'bg-accent-soft'
  document.body.append(probe)
  const acceptSoft = getComputedStyle(probe).backgroundColor
  probe.remove()
  const emptyTexts = [...document.querySelectorAll('p')].filter((item) => item.textContent.trim() === 'Página ainda sem tela no app.')
  const titleNode = emptyTexts[0]?.previousElementSibling ?? null
  const textBlock = titleNode && emptyTexts[0] ? [titleNode.getBoundingClientRect(), emptyTexts[0].getBoundingClientRect()] : null
  const contentBottom = textBlock ? Math.max(...textBlock.map((box) => box.bottom)) : null
  const contentTop = textBlock ? Math.min(...textBlock.map((box) => box.top)) : null
  const contentLeft = textBlock ? Math.min(...textBlock.map((box) => box.left)) : null
  const contentRight = textBlock ? Math.max(...textBlock.map((box) => box.right)) : null
  const heading = document.querySelector('h1')?.textContent.trim() ?? null
  const input = document.querySelector('input[role="combobox"]')
  const form = input?.closest('form') ?? null
  const formBox = form?.getBoundingClientRect() ?? null
  const hit = contentLeft !== null ? document.elementFromPoint((contentLeft + contentRight) / 2, (contentTop + contentBottom) / 2) : null
  return {
    railPresent: rail !== null,
    active,
    activeLabel: activeItem?.getAttribute('aria-label') ?? null,
    activeBg: activeItem ? getComputedStyle(activeItem).backgroundColor : null,
    acceptSoft,
    projectBlock: document.querySelector('nav[aria-label^="Projeto "]') ? 'tools' : document.querySelector('nav[aria-label="Projetos"]') ? 'list' : null,
    railLabels: rail ? [...rail.querySelectorAll('button[aria-label]')].map((item) => item.getAttribute('aria-label')) : [],
    switchVisible: [...document.querySelectorAll('button[aria-label^="Trocar de projeto"]')].length > 0,
    heading,
    emptyCount: emptyTexts.length,
    emptyTitle: titleNode?.textContent.trim() ?? null,
    contentBottom,
    barTop: formBox?.top ?? null,
    contentCovered: hit !== null && textBlock !== null ? hit.closest('form') !== null : null,
    draft: input?.value ?? null,
    usageOpen: document.querySelector('[aria-label="Uso dos planos"]') !== null,
    usageExpanded: [...document.querySelectorAll('button[aria-expanded][aria-controls]')].map((item) => item.getAttribute('aria-expanded')),
  }
}

async function reloadApp() {
  await send('Page.navigate', { url: APP_URL })
  await wait(RELOAD_SETTLE_MS)
  const deadline = Date.now() + READY_TIMEOUT_MS
  while (!(await pageRun(pageReady))) {
    if (Date.now() > deadline) {
      throw new Error('app não ficou pronto (trilho ou barra não apareceram)')
    }
    await wait(READY_POLL_MS)
  }
}

function pageReady() {
  return Boolean(document.querySelector('#app')?.__vue_app__) && document.querySelector('nav[aria-label="Workspace"]') !== null && document.querySelector('input[role="combobox"]') !== null
}

const state = () => pageRun(pageState)

async function goto(label) {
  await clickLabel(label)
  return state()
}

function pageMarkHeading() {
  const heading = document.querySelector('h1')
  if (heading) heading.dataset.marker = 'mantido'
  return heading !== null
}

function pageHeadingMarker() {
  return document.querySelector('h1')?.dataset.marker ?? null
}

function pageFocusInput() {
  document.querySelector('input[role="combobox"]').focus()
  return document.activeElement?.getAttribute('role') ?? null
}

function pageGoToStore(page) {
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia
  pinia._s.get('navigation').goTo(page)
}

function pageFocusLabel(label) {
  const element = [...document.querySelectorAll('button[aria-label]')].find((item) => item.getAttribute('aria-label') === label)
  element?.focus()
  return element !== undefined
}

function pageActiveLabel() {
  const element = document.activeElement
  return {
    label: element?.getAttribute('aria-label') ?? null,
    tag: element?.tagName.toLowerCase() ?? null,
    outlineStyle: element ? getComputedStyle(element).outlineStyle : null,
    outlineWidth: element ? getComputedStyle(element).outlineWidth : null,
  }
}

function pageRailShape() {
  const rail = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const items = [...rail.querySelectorAll('button')].map((item) => ({ label: item.getAttribute('aria-label') ?? item.textContent.trim(), tag: item.tagName.toLowerCase(), type: item.getAttribute('type') }))
  return { anchorsInRail: rail.querySelectorAll('a').length, items }
}

function pageToggleUsage() {
  const avatar = document.querySelector('button[aria-label^="Uso dos planos"]')
  if (!avatar) return { found: false, disabled: null, label: null }
  const info = { found: true, disabled: avatar.disabled, label: avatar.getAttribute('aria-label') }
  if (!avatar.disabled) avatar.click()
  return info
}

function pageClickUsageClose() {
  const close = [...document.querySelectorAll('button[aria-label="Fechar"]')].find((item) => item.closest('[aria-label="Uso dos planos"]'))
  close?.click()
  return close !== undefined
}

// Critério 1: a partir de Conversas (modo ferramenta), os quatro itens do workspace.
async function scenarioInitialAndWorkspace() {
  const scenario = 'Critério 1: página inicial e itens do workspace'
  await reloadApp()
  const initial = await state()
  check(
    scenario,
    'ao abrir, Conversas está ativa (aria-current e fundo accent-soft) e o conteúdo é a página Conversas',
    initial.activeLabel === LABEL.conversas && initial.heading === 'Conversas' && initial.activeBg === initial.acceptSoft,
    { active: initial.active, heading: initial.heading, bg: initial.activeBg, acceptSoft: initial.acceptSoft },
  )
  for (const page of WORKSPACE_PAGES) {
    const before = await state()
    const after = await goto(LABEL[page])
    check(
      scenario,
      `clicar em ${LABEL[page]} muda o conteúdo (bloco vazio com "${PAGE_TITLE[page]}") e o item ganha accent-soft e aria-current`,
      after.emptyCount === 1 && after.emptyTitle === PAGE_TITLE[page] && after.activeLabel === LABEL[page] && after.activeBg === after.acceptSoft && after.heading === null && before.activeLabel !== after.activeLabel && after.active.length === 1,
      { emptyTitle: after.emptyTitle, active: after.active, bg: after.activeBg, heading: after.heading },
    )
  }
}

// Critério 2: páginas de ferramenta (bloco Projeto) a partir de Conversas; depois páginas de lista (lista de Projetos).
async function scenarioProjectBlock() {
  const scenario = 'Critério 2: bloco Projeto ou lista de Projetos conforme a página'
  await reloadApp()
  for (const page of ['mapa', 'backlog', 'plano', 'canvas', 'diff', 'memoria']) {
    const after = await goto(LABEL[page])
    check(scenario, `${LABEL[page]} ativa: bloco Projeto com "Trocar de projeto"`, after.projectBlock === 'tools' && after.switchVisible && after.activeLabel === LABEL[page], {
      block: after.projectBlock,
      switch: after.switchVisible,
    })
  }
  const conversas = await goto(LABEL.conversas)
  check(scenario, 'Conversas ativa: bloco Projeto com "Trocar de projeto"', conversas.projectBlock === 'tools' && conversas.switchVisible, { block: conversas.projectBlock })

  await reloadApp()
  for (const page of ['projetos', 'agentes', 'estatisticas', 'skills']) {
    const after = await goto(LABEL[page])
    check(scenario, `${LABEL[page]} ativa: lista de Projetos e sem "Trocar de projeto"`, after.projectBlock === 'list' && !after.switchVisible && after.activeLabel === LABEL[page], {
      block: after.projectBlock,
      switch: after.switchVisible,
    })
  }
  const config = await goto(LABEL.config)
  check(scenario, 'Configurações ativa: lista de Projetos (regra preservada)', config.projectBlock === 'list' && !config.switchVisible && config.activeLabel === LABEL.config, { block: config.projectBlock })
}

// Critério 3: logo, projetos, Novo projeto e saída de Onboarding.
async function scenarioLogoProjectsOnboarding() {
  const scenario = 'Critério 3: logo, projetos, Novo projeto'
  await reloadApp()
  await goto(LABEL.mapa)
  const switched = await goto(LABEL.switch)
  check(scenario, '"Trocar de projeto" (a partir de Mapa) leva a Projetos', switched.activeLabel === LABEL.projetos && switched.emptyTitle === PAGE_TITLE.projetos, { active: switched.activeLabel, title: switched.emptyTitle })

  const project2 = await goto(LABEL.project2)
  check(scenario, 'projeto da lista (app-agenda) leva a Projetos', project2.activeLabel === LABEL.projetos && project2.emptyTitle === PAGE_TITLE.projetos, { active: project2.activeLabel })
  const project3 = await goto(LABEL.project3)
  check(scenario, 'projeto da lista (site-estudio) leva a Projetos', project3.activeLabel === LABEL.projetos, { active: project3.activeLabel })
  const project1 = await goto(LABEL.project1)
  check(scenario, 'projeto da lista (loja-online) leva a Projetos', project1.activeLabel === LABEL.projetos, { active: project1.activeLabel })

  const logo = await goto(LABEL.logo)
  check(scenario, 'logo leva a Projetos', logo.activeLabel === LABEL.projetos && logo.emptyTitle === PAGE_TITLE.projetos, { active: logo.activeLabel })

  const onboarding = await goto(LABEL.novoProjeto)
  check(
    scenario,
    '"Novo projeto" leva a Onboarding (UiEmpty) com o trilho ainda visível',
    onboarding.emptyTitle === PAGE_TITLE.onboarding && onboarding.railPresent && onboarding.heading === null,
    { title: onboarding.emptyTitle, rail: onboarding.railPresent },
  )
  const exit = await goto(LABEL.logo)
  check(scenario, 'em Onboarding há saída pelo trilho (logo leva a Projetos)', exit.activeLabel === LABEL.projetos && exit.emptyTitle === PAGE_TITLE.projetos)

  await goto(LABEL.novoProjeto)
  await pageRun(pageGoToStore, 'novo-projeto')
  const novoStore = await state()
  check(scenario, 'página "Novo projeto" (store): o item Projetos fica ativo enquanto ela aparece', novoStore.activeLabel === LABEL.projetos && novoStore.emptyTitle === PAGE_TITLE['novo-projeto'], {
    active: novoStore.activeLabel,
    title: novoStore.emptyTitle,
  })
  observe('"Novo projeto" (página) só é alcançada pela store: nenhum item do trilho leva a ela (o botão Novo projeto leva a Onboarding)', 'confirmado no DOM')
}

// Critério 4: cada página com um bloco Vazio, barra sem cobrir o bloco, e sem erro de console.
async function scenarioEveryPageHasContent() {
  const scenario = 'Critério 4: toda página tem conteúdo, sem tela em branco nem erro'
  await reloadApp()
  const checkPage = async (page, after) => {
    check(scenario, `${PAGE_TITLE[page]}: um só bloco Vazio com o nome da página`, after.emptyCount === 1 && after.emptyTitle === PAGE_TITLE[page] && after.heading === null, {
      count: after.emptyCount,
      title: after.emptyTitle,
    })
    check(
      scenario,
      `${PAGE_TITLE[page]}: a barra de ação não cobre o bloco Vazio`,
      after.contentBottom !== null && after.barTop !== null && after.contentBottom <= after.barTop && after.contentCovered === false,
      { contentBottom: after.contentBottom, barTop: after.barTop, covered: after.contentCovered },
    )
  }
  for (const page of TOOL_PAGES) {
    await checkPage(page, await goto(LABEL[page]))
  }
  await reloadApp()
  for (const page of [...WORKSPACE_PAGES, 'config']) {
    const labelKey = page === 'config' ? LABEL.config : LABEL[page]
    await checkPage(page, await goto(labelKey))
  }
  await reloadApp()
  const conversas = await goto(LABEL.conversas)
  check(scenario, 'Conversas: feed e barra presentes e sem bloco Vazio', conversas.heading === 'Conversas' && conversas.emptyCount === 0, { heading: conversas.heading, empty: conversas.emptyCount })
}

// Critério 6: Tab alcança os itens; Enter e Espaço ativam.
async function scenarioTabAndKeys() {
  const scenario = 'Critério 6: alcance por Tab e ativação por Enter e Espaço'
  await reloadApp()
  const shape = await pageRun(pageRailShape)
  check(scenario, 'todos os itens do trilho são <button type="button">, sem <a> no trilho', shape.anchorsInRail === 0 && shape.items.every((item) => item.tag === 'button' && item.type === 'button'), {
    anchors: shape.anchorsInRail,
    nonButtons: shape.items.filter((item) => item.tag !== 'button' || item.type !== 'button').map((item) => item.label),
  })

  const reachedTools = await tabReach(LABEL.logo)
  const toolsMissing = [LABEL.logo, LABEL.switch, LABEL.mapa, LABEL.backlog, LABEL.conversas, LABEL.plano, LABEL.canvas, LABEL.diff, LABEL.memoria, LABEL.config, LABEL.toggle].filter(
    (label) => !reachedTools.labels.has(label),
  )
  check(scenario, 'Tab percorre o trilho no modo ferramenta (Conversas): logo, Trocar de projeto, as 6 ferramentas, Configurações e recolher', toolsMissing.length === 0, {
    missing: toolsMissing,
    presses: reachedTools.presses,
  })
  observe('foco visível do trilho (contorno do navegador ao Tab, modo ferramenta)', `${reachedTools.withOutline} de ${reachedTools.steps} passos com contorno; exemplo: ${JSON.stringify(reachedTools.first)}`)

  await goto(LABEL.projetos)
  const reachedList = await tabReach(LABEL.logo)
  const listMissing = [LABEL.logo, LABEL.projetos, LABEL.agentes, LABEL.estatisticas, LABEL.skills, LABEL.project1, LABEL.project2, LABEL.project3, LABEL.novoProjeto, LABEL.config, LABEL.toggle].filter(
    (label) => !reachedList.labels.has(label),
  )
  check(scenario, 'Tab percorre o trilho no modo lista (Projetos): logo, workspace, projetos, Novo projeto, Configurações e recolher', listMissing.length === 0, { missing: listMissing })

  await pageRun(pageFocusLabel, LABEL.agentes)
  await pressKey(KEY_ENTER)
  const afterEnter = await state()
  check(scenario, 'Enter sobre "Agentes e camadas" ativa a página', afterEnter.activeLabel === LABEL.agentes && afterEnter.emptyTitle === PAGE_TITLE.agentes, { active: afterEnter.activeLabel })

  await pageRun(pageFocusLabel, LABEL.skills)
  await pressKey(KEY_SPACE)
  const afterSpace = await state()
  check(scenario, 'Espaço sobre "Skills" ativa a página', afterSpace.activeLabel === LABEL.skills && afterSpace.emptyTitle === PAGE_TITLE.skills, { active: afterSpace.activeLabel })
}

async function tabReach(startLabel) {
  await pageRun(pageFocusLabel, startLabel)
  const labels = new Set()
  const outlines = []
  for (let press = 0; press < TAB_PRESSES; press += 1) {
    await pressKey(KEY_TAB)
    const active = await pageRun(pageActiveLabel)
    if (active.label !== null) {
      labels.add(active.label)
      outlines.push(active)
    }
  }
  const withOutline = outlines.filter((item) => item.outlineStyle !== 'none').length
  return { labels, presses: TAB_PRESSES, steps: outlines.length, withOutline, first: outlines[0] ?? null }
}

// Falha: o rascunho da barra de ação e a página ativa não podem se perder ao trocar de página.
async function scenarioDraftAndSameRoute() {
  const scenario = 'Falhas: rascunho, recarga e clique na página ativa'
  await reloadApp()
  await goto(LABEL.conversas)
  await pageRun(pageFocusInput)
  await send('Input.insertText', { text: DRAFT_TEXT })
  await wait(SETTLE_MS)
  await goto(LABEL.mapa)
  const back = await goto(LABEL.conversas)
  check(scenario, 'trocar de página (Mapa) e voltar preserva o rascunho da barra de ação', back.draft === DRAFT_TEXT, { draft: back.draft })

  await pageRun(pageMarkHeading)
  await clickLabel(LABEL.conversas)
  const samePage = await state()
  check(scenario, 'clicar na página já ativa não remonta o conteúdo nem perde o rascunho', (await pageRun(pageHeadingMarker)) === 'mantido' && samePage.draft === DRAFT_TEXT, {
    marker: await pageRun(pageHeadingMarker),
    draft: samePage.draft,
  })
  await pageRun(() => {
    const input = document.querySelector('input[role="combobox"]')
    input.value = ''
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

// Falha: o painel de uso não pode ficar preso durante a navegação.
async function scenarioUsagePanel() {
  const scenario = 'Falhas: painel de uso não fica preso na navegação'
  await reloadApp()
  const avatar = await pageRun(pageToggleUsage)
  await wait(SETTLE_MS)
  const openState = await state()
  if (avatar.disabled) {
    observe('painel de uso: NÃO VERIFICADO', `avatar "${avatar.label}" desabilitado (openable falso sem dados de uso do backend); o painel não abre no ambiente de mock`)
    await goto(LABEL.agentes)
    check(scenario, 'com o avatar desabilitado (sem dados), a navegação segue funcionando (Agentes ativa)', (await state()).activeLabel === LABEL.agentes)
    return
  }
  check(scenario, 'controle: o painel de uso abre pelo avatar', avatar.found && openState.usageOpen === true, { avatar, openState: openState.usageExpanded })

  await goto(LABEL.agentes)
  const navigated = await state()
  check(scenario, 'com o painel aberto, a navegação continua funcionando (Agentes ativa)', navigated.activeLabel === LABEL.agentes && navigated.emptyTitle === PAGE_TITLE.agentes, { active: navigated.activeLabel })

  const closeClicked = await pageRun(pageClickUsageClose)
  await wait(SETTLE_MS)
  const closed = await state()
  check(scenario, 'o painel fecha pelo "Fechar" depois de navegar (não fica preso)', closeClicked && closed.usageOpen === false, { closeClicked, usageOpen: closed.usageOpen })
}

// Falha: o item ativo e o bloco Projeto seguem sincronizados numa sequência de cliques.
async function scenarioSequence() {
  const scenario = 'Falhas: item ativo e bloco Projeto em sincronia numa sequência'
  await reloadApp()
  const sequence = [
    { label: LABEL.mapa, active: LABEL.mapa, block: 'tools' },
    { label: LABEL.backlog, active: LABEL.backlog, block: 'tools' },
    { label: LABEL.conversas, active: LABEL.conversas, block: 'tools' },
    { label: LABEL.plano, active: LABEL.plano, block: 'tools' },
    { label: LABEL.switch, active: LABEL.projetos, block: 'list' },
    { label: LABEL.skills, active: LABEL.skills, block: 'list' },
    { label: LABEL.config, active: LABEL.config, block: 'list' },
    { label: LABEL.logo, active: LABEL.projetos, block: 'list' },
    { label: LABEL.agentes, active: LABEL.agentes, block: 'list' },
  ]
  for (const step of sequence) {
    const after = await goto(step.label)
    check(scenario, `após ${step.label}: um só item ativo (${step.active}) e bloco ${step.block}`, after.active.length === 1 && after.activeLabel === step.active && after.projectBlock === step.block, {
      active: after.active,
      block: after.projectBlock,
    })
  }
}

// Registra o que o trilho oferece em cada modo: sem caminho de volta às ferramentas a partir da lista (achado de design).
async function scenarioModeExit() {
  const scenario = 'Achado de design: caminho do modo lista para o modo ferramenta'
  await reloadApp()
  const tools = await state()
  await goto(LABEL.projetos)
  const list = await state()
  const toolLabels = [LABEL.mapa, LABEL.backlog, LABEL.conversas, LABEL.plano, LABEL.canvas, LABEL.diff, LABEL.memoria]
  const reachable = toolLabels.filter((label) => list.railLabels.includes(label))
  observe(
    `${scenario}`,
    `em Projetos (modo lista) o trilho mostra ${JSON.stringify(list.railLabels)}; ferramentas visíveis: ${reachable.length} de ${toolLabels.length}. Em Conversas (modo ferramenta) o trilho mostrava ${tools.railLabels.length} itens.`,
  )
  check(scenario, 'controle: o modo ferramenta mostra as 7 ferramentas e o modo lista não mostra nenhuma', tools.railLabels.includes(LABEL.mapa) && reachable.length === 0, { tools: tools.railLabels, list: list.railLabels })
}

async function runScenario(scenario, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, 'cenário roda até o fim', false, error.message)
  }
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: VIEWPORT.width, height: VIEWPORT.height, scale: 1 } })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Runtime.enable')
    await send('Page.enable')
    await send('Emulation.setDeviceMetricsOverride', VIEWPORT)
    await runScenario('Critério 1: página inicial e itens do workspace', scenarioInitialAndWorkspace)
    await runScenario('Critério 2: bloco Projeto ou lista de Projetos conforme a página', scenarioProjectBlock)
    await runScenario('Critério 3: logo, projetos, Novo projeto', scenarioLogoProjectsOnboarding)
    await runScenario('Critério 4: toda página tem conteúdo, sem tela em branco nem erro', scenarioEveryPageHasContent)
    await runScenario('Critério 6: alcance por Tab e ativação por Enter e Espaço', scenarioTabAndKeys)
    await runScenario('Falhas: rascunho, recarga e clique na página ativa', scenarioDraftAndSameRoute)
    await runScenario('Falhas: painel de uso não fica preso na navegação', scenarioUsagePanel)
    await runScenario('Falhas: item ativo e bloco Projeto em sincronia numa sequência', scenarioSequence)
    await runScenario('Achado de design: caminho do modo lista para o modo ferramenta', scenarioModeExit)
    check('Critério 4 (console)', 'nenhuma exceção nem console.error durante todo o roteiro', runtimeErrors.length === 0, runtimeErrors.slice(0, 5))
    await screenshot('navegacao-final')
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify({ checks: results, observacoes: observations, erros: runtimeErrors }, null, 2))
  for (const result of results) {
    console.log(`${result.passed ? 'PASSOU' : 'FALHOU'} | ${result.scenario} | ${result.name} | ${JSON.stringify(result.detail)}`)
  }
  for (const observation of observations) {
    console.log(`OBSERVAÇÃO | ${observation.name} | ${observation.value}`)
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
