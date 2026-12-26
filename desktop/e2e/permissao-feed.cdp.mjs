// E2E da Forma D (permissão no feed, etapas 8b) e da PA-3 (ícone do projeto no agente). Uso (via permissao-feed-rodar.sh): node e2e/permissao-feed.cdp.mjs <pre|run|post|report> <fake>
// Os eventos entram pelo listener real do app (o handler registrado em plugin:event|listen é capturado antes do app montar).
// Permitir/Negar são cliques reais: o answer_permission roda no backend com um id que ele não conhece (resposta tardia = Ok, sem erro).
// O desfecho (permission-closed) vem do evento injetado; o efeito no backend (comando executado ou não) é coberto por agentes-pasta-rodar.sh.
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-permissao-feed'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e8b'
const DEV_CONFIG = JSON.parse(readFileSync('src-tauri/tauri.dev.conf.json', 'utf8'))
const DEV_WINDOW_TITLE = DEV_CONFIG.app.windows[0].title

const VOKIA_EVENT = 'vokia://event'
const SETTLE_MS = 300
const UI_TIMEOUT_MS = 6000
const HOVER_SETTLE_MS = 500
const CLICK_ATTEMPTS = 5
const PERMISSION_LIMIT_MS = 300000
const COUNTDOWN_TICK_MS = 1000
const PROBE_AGENT = 'ember'
const COMPACT_WIDTH_CLASS = 'w-fit'
const EXPANDED_WIDTH_CLASS = 'w-full'
const MOTION_PREFERENCE = (value) => ({ features: [{ name: 'prefers-reduced-motion', value }] })
const FIVE_MINUTES_LABEL = /^0[45]:[0-9]{2}$/
const PROJECT_SYMBOLS = ['target', 'diamond', 'square']
const COMMAND = 'git tag etiqueta-lenta'
const TRICKY_COMMAND = 'echo "<b>negrito</b> & \'aspas\'" ação\nsegunda linha'
const PNG_NAMES = {
  card: '01-cartao-e-barra-compacta.png',
  inline: '02-barra-expandida-com-decisao.png',
  results: '03-feed-aprovado-negado-expirou.png',
  reduced: '04-reduced-motion-anel-fixo.png',
  iconsActive: '05-pa3-agente-ativo-com-icones.png',
  iconsIdle: '06-pa3-agente-livre-sem-icone.png',
}

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-permissao-feed.md',
  title: 'Forma D · Permissão no feed (8b) e PA-3 · ícone do projeto no agente',
  scriptName: 'permissao-feed.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/permissao-feed-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const TEAM = STORE('team')
const CARDS = `document.querySelectorAll('[data-testid="permission-card"]')`
const RESULTS = `[...document.querySelectorAll('[data-testid="permission-result"]')].map((el) => el.textContent.trim().replace(/\\s+/g, ' '))`
const INLINE = `document.querySelector('[data-testid="permission-inline"]')`
const RING = `document.querySelector('form svg')`
const PILL = `document.querySelector('form')`

// Roda antes dos scripts da página: conta os setInterval de 1 s vivos (os timers dos cartões).
const INIT_SCRIPT = `(() => {
  const liveIntervals = new Set()
  const realSet = window.setInterval.bind(window)
  const realClear = window.clearInterval.bind(window)
  window.setInterval = (fn, ms, ...rest) => { const id = realSet(fn, ms, ...rest); if (ms === ${COUNTDOWN_TICK_MS}) liveIntervals.add(id); return id }
  window.clearInterval = (id) => { liveIntervals.delete(id); return realClear(id) }
  window.__liveTickers = () => liveIntervals.size
})()`

// O Tauri não deixa trocar o invoke, então o handler do evento da Vokia é achado entre os callbacks registrados por sonda:
// o que muda o estado de um agente no store é o do app. Roda com o app já assentado, quando não há invoke em voo.
const RUN_CALLBACK = 'window.__TAURI_INTERNALS__.runCallback'
const vokiaPayload = (payload) => JSON.stringify({ event: VOKIA_EVENT, id: 0, payload })

async function findVokiaHandler() {
  const probe = (id) => `(() => {
    const team = ${TEAM}
    const before = team.states.${PROBE_AGENT}
    ${RUN_CALLBACK}(${id}, ${vokiaPayload({ type: 'agent-state', agent: PROBE_AGENT, state: 'waiting', projectId: null })})
    const changed = team.states.${PROBE_AGENT} !== before
    team.states.${PROBE_AGENT} = before
    return changed
  })()`
  const ids = await evaluate('[...window.__TAURI_INTERNALS__.callbacks.keys()]')
  for (const id of ids) {
    if ((await evaluate(probe(id))) === true) return id
  }
  return null
}

let vokiaHandler = null
const emit = async (payload) => {
  await evaluate(`${RUN_CALLBACK}(${vokiaHandler}, ${vokiaPayload(payload)})`)
  await sleep(SETTLE_MS)
}

const permissionEvent = (id, overrides = {}) => ({
  type: 'permission', id, projectId: null, agent: 'vexa', tool: 'Bash', detail: COMMAND,
  expiresAt: Date.now() + PERMISSION_LIMIT_MS, approvedBefore: 0, ...overrides,
})
const closedEvent = (id, outcome) => ({ type: 'permission-closed', id, projectId: null, outcome })
const stateEvent = (agent, state, projectId = null) => ({ type: 'agent-state', agent, state, projectId })

const screenshot = async (name) => {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}

const feedErrors = () => evaluate(`${TEAM}.feed.filter((e) => e.type === 'error').map((e) => e.message)`)
const cardCount = () => evaluate(`${CARDS}.length`)
const pillIsCompact = () => evaluate(`${PILL}.classList.contains('${COMPACT_WIDTH_CLASS}') && !${PILL}.classList.contains('${EXPANDED_WIDTH_CLASS}')`)
const ringAnimation = () => evaluate(`getComputedStyle(${RING}).animationName`)
const ringStrokeClass = () => evaluate(`${RING}.querySelector('circle:last-of-type').getAttribute('class')`)
const statusLine = () => evaluate(`${PILL}.querySelector('span.truncate')?.textContent.trim() ?? ''`)
const bodyHas = (text) => evaluate(`document.body.innerText.includes(${JSON.stringify(text)})`)

async function hoverPill() {
  const point = await evaluate(`(() => { const box = ${PILL}.getBoundingClientRect(); return { x: box.left + 12, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await sleep(HOVER_SETTLE_MS)
}

// O ponteiro sintético às vezes não expande a barra de primeira: repete até a linha de decisão existir e devolve o texto dela.
async function expandBar() {
  for (let attempt = 0; attempt < CLICK_ATTEMPTS; attempt++) {
    await hoverPill()
    const text = await waitUntil(() => evaluate(`${INLINE}?.innerText ?? null`), UI_TIMEOUT_MS / CLICK_ATTEMPTS)
    if (text !== null) return text
  }
  return null
}

async function leavePill() {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 2, y: 2 })
  await sleep(HOVER_SETTLE_MS)
}

// A conversa rola até o fim logo depois do cartão aparecer e a barra recolhe se o ponteiro sair: espera assentar e tenta de novo se o alvo sumiu.
async function clickButton(scopeJs, label, { hover = false } = {}) {
  for (let attempt = 0; attempt < CLICK_ATTEMPTS; attempt++) {
    if (hover) await hoverPill()
    await sleep(HOVER_SETTLE_MS)
    try {
      await clickElement(`[...((${scopeJs})?.querySelectorAll('button') ?? [])].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`)
      await sleep(SETTLE_MS)
      return
    } catch (error) {
      if (!error.message.startsWith('elemento não encontrado')) throw error
    }
  }
  throw new Error(`botão "${label}" não encontrado em ${CLICK_ATTEMPTS} tentativas`)
}

async function resetFeed() {
  await evaluate(`(() => { const team = ${TEAM}; team.feed = []; team.permissions = []; ${STORE('decisions')}.pending = [] })()`)
  await sleep(SETTLE_MS)
}

async function createProjects() {
  const root = mkdtempSync(join(tmpdir(), 'vokia-e2e8b-'))
  const created = []
  for (const [index, symbol] of PROJECT_SYMBOLS.entries()) {
    const path = join(root, `projeto-${index}`)
    mkdirSync(path)
    const result = await invoke('create_project', { input: { name: `Projeto ${symbol}`, symbol, description: '', origin: { kind: 'folder', path } } })
    if (result.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(result)}`)
    created.push(result.ok)
  }
  const selected = await invoke('select_project', { id: created[0].id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  return created
}

async function reloadWithListener() {
  await send('Page.enable')
  await send('Page.addScriptToEvaluateOnNewDocument', { source: INIT_SCRIPT })
  await send('Page.reload')
  await sleep(SETTLE_MS * 4)
  await waitForAppMount()
  await sleep(SETTLE_MS * 6)
  vokiaHandler = await waitUntil(findVokiaHandler, UI_TIMEOUT_MS * 5)
  if (vokiaHandler === null) throw new Error('o app não registrou o listener do evento da Vokia depois do reload')
  await sleep(SETTLE_MS * 2)
}

const nativeWindowTitles = () =>
  spawnSync('powershell', ['-NoProfile', '-Command', "Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { $_.MainWindowTitle }"], { encoding: 'utf8' }).stdout
    .split(/\r?\n/).map((line) => line.trim()).filter(Boolean)

const RUN = {
  async fake() {
    const titles = nativeWindowTitles()
    check(`identidade dev: a janela do app tem o título de tauri.dev.conf.json ("${DEV_WINDOW_TITLE}")`, titles.includes(DEV_WINDOW_TITLE), titles.slice(0, 8))

    const projects = await createProjects()
    await reloadWithListener()
    const [projectA, projectB, projectC] = projects.map((project) => project.id)

    // ---------- critério 1: cartão vivo, agente aguardando, barra compacta ----------
    await send('Emulation.setEmulatedMedia', MOTION_PREFERENCE('no-preference'))
    // Foco ou ponteiro sobre a barra ao abrir o app a expandem: o roteiro parte sempre da barra compacta.
    await evaluate('document.activeElement?.blur()')
    await leavePill()
    await emit(stateEvent('vexa', 'thinking', projectA))
    check('antes do pedido o agente está "pensando" (pontinhos)', (await evaluate(`${TEAM}.thinkingAgent?.id === 'vexa'`)) === true)
    await emit(permissionEvent('p1', { projectId: projectA }))
    await emit(stateEvent('vexa', 'waiting', projectA))
    check('critério 1: UM cartão com o comando literal em <code>', (await cardCount()) === 1 && (await evaluate(`${CARDS}[0].querySelector('code').textContent`)) === COMMAND)
    const cardText = await evaluate(`${CARDS}[0].innerText`)
    check('critério 1: cartão mostra "aguardando você", Permitir, Negar e a pista da barra', ['aguardando você', 'Permitir', 'Negar', 'também dá para decidir na barra', '(Bash)'].every((part) => cardText.includes(part)), cardText)
    check('critério 1: contagem começa em 05:00/04:5x', FIVE_MINUTES_LABEL.test(await evaluate(`document.querySelector('[data-testid="permission-countdown"]').textContent.trim()`)))
    check('critério 8: primeira vez neste projeto', cardText.includes('Primeira vez neste projeto'), cardText)
    check('critério 1: agente em waiting some dos pontinhos "pensando"', (await evaluate(`${TEAM}.thinkingAgent?.id ?? null`)) === null)
    check('critério 1: barra em "Precisa de você"', (await statusLine()).startsWith('Precisa de você'), await statusLine())
    check('critério 7: barra compacta NÃO expandiu e não mostra a linha de decisão', (await evaluate(`${INLINE} === null`)) === true && (await pillIsCompact()) === true, await evaluate(`({ hover: ${PILL}.matches(':hover'), focus: ${PILL}.matches(':focus-within'), classes: ${PILL}.className })`))
    check('critério 7: anel vermelho (stroke-danger) pulsando', (await ringStrokeClass()).includes('stroke-danger') && (await ringAnimation()) === 'pulse', `${await ringStrokeClass()} / ${await ringAnimation()}`)
    await screenshot(PNG_NAMES.card)

    // ---------- critério 7: reduced-motion ----------
    await send('Emulation.setEmulatedMedia', MOTION_PREFERENCE('reduce'))
    await sleep(SETTLE_MS)
    check('critério 7: com prefers-reduced-motion o anel segue vermelho e fixo', (await ringAnimation()) === 'none' && (await ringStrokeClass()).includes('stroke-danger'), await ringAnimation())
    await screenshot(PNG_NAMES.reduced)
    await send('Emulation.setEmulatedMedia', MOTION_PREFERENCE('no-preference'))

    // ---------- barra expandida: mesma fonte, linha com os mesmos botões ----------
    const inlineText = await expandBar()
    check('critério 1: barra expandida pelo usuário mostra a linha com o comando e Permitir/Negar', inlineText !== null && inlineText.includes(COMMAND) && inlineText.includes('Permitir') && inlineText.includes('Negar'), inlineText)
    await screenshot(PNG_NAMES.inline)

    // ---------- critério 2/6: Permitir na barra; a outra superfície já decidiu ----------
    await clickButton(INLINE, 'Permitir', { hover: true })
    check('critério 6: Permitir sobre pedido que o backend não conhece não gera erro visível', (await feedErrors()).length === 0, await feedErrors())
    check('uma resposta isolada não remove o pedido: quem fecha é o backend', (await cardCount()) === 1)
    await emit(closedEvent('p1', 'allowed'))
    check('critério 2: cartão e linha da barra somem e o feed ganha "✓ Aprovado: <comando>"', (await cardCount()) === 0 && (await evaluate(`${INLINE} === null`)) === true && (await evaluate(RESULTS)).includes(`✓ Aprovado: ${COMMAND}`), await evaluate(RESULTS))
    await emit(closedEvent('p1', 'allowed'))
    check('permission-closed repetido não duplica a linha', (await evaluate(RESULTS)).length === 1)
    await emit(closedEvent('desconhecido', 'denied'))
    check('permission-closed de id desconhecido não cria linha', (await evaluate(RESULTS)).length === 1)
    await leavePill()

    // ---------- critério 3: Negar no cartão ----------
    await emit(permissionEvent('p2', { projectId: projectA, approvedBefore: 1 }))
    check('critério 8: 2º pedido mostra "Permitido 1 vez neste projeto"', (await evaluate(`${CARDS}[0].innerText`)).includes('Permitido 1 vez neste projeto'))
    await clickButton(`${CARDS}[0]`, 'Negar')
    check('critério 6: Negar sem pedido conhecido no backend não gera erro visível', (await feedErrors()).length === 0, await feedErrors())
    await emit(closedEvent('p2', 'denied'))
    check('critério 3: Negar — cartão some e o feed ganha "✕ Negado: <comando>"', (await cardCount()) === 0 && (await evaluate(RESULTS)).includes(`✕ Negado: ${COMMAND}`), await evaluate(RESULTS))
    await emit(stateEvent('vexa', 'thinking', projectA))
    check('critério 2: depois do desfecho o agente volta a "pensando"', (await evaluate(`${TEAM}.thinkingAgent?.id === 'vexa'`)) === true)

    // ---------- critério 4/5: expirar, repetir ----------
    await emit(stateEvent('vexa', 'waiting', projectA))
    await emit(permissionEvent('p3', { projectId: projectA, approvedBefore: 2, expiresAt: Date.now() - COUNTDOWN_TICK_MS }))
    await sleep(COUNTDOWN_TICK_MS * 2)
    check('critério 4: contagem em 00:00 e o cartão continua (quem expira é o backend)', (await evaluate(`document.querySelector('[data-testid="permission-countdown"]').textContent.trim()`)) === '00:00' && (await cardCount()) === 1)
    check('critério 8: "Permitido 2 vezes neste projeto"', (await evaluate(`${CARDS}[0].innerText`)).includes('Permitido 2 vezes neste projeto'))
    await emit(closedEvent('p3', 'expired'))
    check('critério 4: expirou — cartão some e o feed ganha "⏱ Expirou sem resposta: <comando>"', (await cardCount()) === 0 && (await evaluate(RESULTS)).includes(`⏱ Expirou sem resposta: ${COMMAND}`), await evaluate(RESULTS))
    await emit(permissionEvent('p4', { projectId: projectA }))
    check('critério 5: a mesma ação de novo gera novo cartão', (await cardCount()) === 1)
    await emit(closedEvent('p4', 'allowed'))
    check('critério 5: e uma nova linha de registro (4 no total)', (await evaluate(RESULTS)).length === 4, await evaluate(RESULTS))
    await screenshot(PNG_NAMES.results)

    // ---------- literal: HTML, aspas, acento, quebra de linha ----------
    await emit(permissionEvent('p5', { projectId: projectA, detail: TRICKY_COMMAND }))
    check('comando com <b>, aspas, acento e quebra de linha aparece literal, sem HTML interpretado', (await evaluate(`${CARDS}[0].querySelector('code').textContent`)) === TRICKY_COMMAND && (await evaluate(`${CARDS}[0].querySelector('code b') === null`)) === true)
    await emit(closedEvent('p5', 'denied'))
    check('o registro do comando com HTML também é literal', (await evaluate(`document.querySelectorAll('[data-testid="permission-result"] b').length`)) === 0 && (await evaluate(RESULTS)).at(-1).includes('<b>negrito</b>'), await evaluate(RESULTS))

    // ---------- dois pedidos, critério 10 ----------
    await resetFeed()
    await emit(permissionEvent('q1', { projectId: projectA, agent: 'vexa' }))
    await emit(permissionEvent('q2', { projectId: projectB, agent: 'ember', detail: 'npm publish' }))
    await emit({ type: 'decision', id: 77, agent: 'vexa', kind: 'aprovacao', title: 'Adotar qrcode', detail: 'detalhe', options: [], projectId: projectA })
    check('dois pedidos pendentes = dois cartões', (await cardCount()) === 2)
    check('critério 10: 2 permissões + 1 decisão = contador 3 na fila "Precisa de você"', (await evaluate(`document.querySelector('[data-testid="decisions-count"]')?.textContent.trim()`)) === '3', await evaluate(`document.querySelector('[data-testid="decisions-count"]')?.textContent`))
    const twoInline = await expandBar()
    check('barra expandida com 2 pedidos mostra o primeiro e "1 de 2"', twoInline !== null && twoInline.includes(COMMAND) && twoInline.includes('1 de 2'), twoInline)
    await leavePill()
    await emit(closedEvent('q1', 'denied'))
    await emit(closedEvent('q2', 'allowed'))

    // ---------- timers limpos ----------
    await resetFeed()
    await sleep(COUNTDOWN_TICK_MS)
    const baseline = await evaluate('window.__liveTickers()')
    await emit(permissionEvent('t1', { projectId: projectA }))
    await emit(permissionEvent('t2', { projectId: projectA }))
    const withCards = await evaluate('window.__liveTickers()')
    await emit(closedEvent('t1', 'denied'))
    await emit(closedEvent('t2', 'denied'))
    const after = await evaluate('window.__liveTickers()')
    check('dois cartões criam dois timers de 1 s e fechar os dois não deixa nenhum vivo', withCards === baseline + 2 && after === baseline, `base=${baseline} com=${withCards} depois=${after}`)

    // ---------- PA-3: ícone do projeto só com o agente ativo ----------
    await resetFeed()
    await emit(stateEvent('vexa', 'idle', projectA))
    await emit(stateEvent('vexa', 'idle', projectB))
    await emit(stateEvent('vexa', 'idle', projectC))
    const iconsOf = (agent) => evaluate(`(() => { const li = [...document.querySelectorAll('aside li')].find((item) => item.textContent.includes(${JSON.stringify(agent)})); return [...(li?.querySelectorAll('[data-testid="agent-project-icons"] [role="img"]') ?? [])].map((el) => el.getAttribute('title')) })()`)
    const overflowOf = () => evaluate(`document.querySelector('[data-testid="agent-project-icons"]')?.textContent.trim() ?? ''`)
    const listVisible = await waitUntil(() => evaluate(`Boolean(document.querySelector('aside li'))`), UI_TIMEOUT_MS)
    check('PA-3: a lista de agentes está na tela', listVisible === true)
    check('PA-3 (3): agente livre não mostra ícone', (await iconsOf('Vexa')).length === 0, await iconsOf('Vexa'))
    await screenshot(PNG_NAMES.iconsIdle)
    await emit(stateEvent('vexa', 'thinking', projectA))
    check('PA-3 (1): agente ativo no projeto A mostra o ícone com o nome do projeto no title', JSON.stringify(await iconsOf('Vexa')) === JSON.stringify(['Projeto target']), await iconsOf('Vexa'))
    check('PA-3: o ícone vem do catálogo (svg do símbolo "target", size-3.5 = 14 px)', (await evaluate(`document.querySelector('[data-testid="agent-project-icons"] svg')?.getBoundingClientRect().width`)) === 14)
    check('PA-3: outro agente (Ember) livre segue sem ícone', (await iconsOf('Ember')).length === 0, await iconsOf('Ember'))
    await emit(stateEvent('vexa', 'thinking', projectB))
    check('PA-3 (2): dois projetos ativos = dois ícones, cada um com seu nome', JSON.stringify(await iconsOf('Vexa')) === JSON.stringify(['Projeto target', 'Projeto diamond']), await iconsOf('Vexa'))
    await emit(stateEvent('vexa', 'waiting', projectC))
    check('PA-3 (5): três projetos ativos = dois ícones e "+1"', (await iconsOf('Vexa')).length === 2 && (await overflowOf()).includes('+1'), `${await iconsOf('Vexa')} / ${await overflowOf()}`)
    await screenshot(PNG_NAMES.iconsActive)
    await emit(stateEvent('vexa', 'idle', projectA))
    await emit(stateEvent('vexa', 'idle', projectB))
    await emit(stateEvent('vexa', 'idle', projectC))
    check('PA-3 (3): voltou ao repouso, o ícone some', (await iconsOf('Vexa')).length === 0, await iconsOf('Vexa'))
    check('nenhum erro visível ao longo do roteiro', (await feedErrors()).length === 0, await feedErrors())
  },
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
  if (MODE === 'pre') return resetDataDir()
  if (MODE === 'post') return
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
