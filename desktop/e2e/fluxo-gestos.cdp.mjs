// E2E dos gestos do canvas do fluxo. Uso (via fluxo-gestos-rodar.sh): node e2e/fluxo-gestos.cdp.mjs
// App Tauri real e banco isolado; todo gesto usa eventos reais de mouse, roda e teclado do CDP.
// Cobre o que os roteiros OG-18 não cobrem: arrastar nó, seleção por quadrado, zoom (botões, roda, recentrar),
// pan com espaço, curvar a seta pela alça e a troca de idioma ao vivo na legenda e na barra da seta.
import { selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 600
const DRAG_STEPS = 12
const NODE_SHIFT_PX = 90
const MARQUEE_MARGIN_PX = 40
const WHEEL_DELTA = -240
const PAN_PX = 120
const BEND_PX = 70
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
// Em modo composition o `$i18n` só expõe `locale`; a tradução sai do `$t` global.
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const SVG = `document.querySelector('[data-flow-canvas] svg[role=group]')`
const NODE = (name) => `document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(name)}]')`
const CHIP = (label) => `document.querySelector('button.touch-none[aria-label=${JSON.stringify(label)}]')`
const SELECTED_LINE = `document.querySelector('[data-flow-canvas] svg path.stroke-ink-pen')`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-fluxo-gestos.md',
  title: 'Canvas do fluxo · gestos, zoom e idioma',
  scriptName: 'fluxo-gestos.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-gestos-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key) => evaluate(`${T_JS}(${JSON.stringify(key)})`)
const mouse = (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...extra })
const key = (type, k, code) => send('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode: code === 'Space' ? 32 : 27 })
const centerOf = (js) =>
  evaluate(`(() => { const e = ${js}; if (!e) return null; const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
const rectOf = (js) => evaluate(`(() => { const b = ${js}.getBoundingClientRect(); return { left: b.left, top: b.top, right: b.right, bottom: b.bottom } })()`)
const viewBox = async () => (await evaluate(`${SVG}.getAttribute('viewBox')`)).split(' ').map(Number)
// Nó com problema de validação pinta de vermelho por cima do realce; o menu "organizar" só abre com dois ou mais selecionados.
const organizeMenuOpen = async () => evaluate(`Boolean(document.querySelector(${JSON.stringify(`[role=group][aria-label="${await translate('orchestration.organize')}"]`)}))`)

async function dragBetween(from, to, extra = {}) {
  await mouse('mouseMoved', from.x, from.y, extra)
  await mouse('mousePressed', from.x, from.y, extra)
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    await mouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1, ...extra })
  }
  await mouse('mouseReleased', to.x, to.y, extra)
  await sleep(400)
}

async function pressEscape() {
  await key('keyDown', 'Escape', 'Escape')
  await key('keyUp', 'Escape', 'Escape')
  await sleep(SETTLE_MS)
}

async function openTeamFlow() {
  await selectBaseProject(evaluate, { composer: false })
  await navigate('mapa')
  await sleep(SETTLE_MS * 2)
  await clickElement(`document.querySelector('section ul > li button')`)
  await sleep(SETTLE_MS * 2)
  const box = await rectOf(SVG)
  const rowY = box.top + (box.bottom - box.top) * 0.4
  // O elenco muda com o time; os dois primeiros agentes da paleta servem a todos os gestos.
  const gateways = [await translate('orchestration.gatewayParallel'), await translate('orchestration.gatewayExclusive')]
  const names = await evaluate(`[...document.querySelectorAll('section ul > li > button.touch-none')].map((b) => b.getAttribute('aria-label')).filter((name) => !${JSON.stringify(gateways)}.includes(name)).slice(0, 2)`)
  if (names.length < 2) throw new Error(`o time precisa de dois agentes na paleta: ${JSON.stringify(names)}`)
  for (const [name, fraction] of [[names[0], 0.2], [names[1], 0.75]]) {
    if (!(await evaluate(`Boolean(${NODE(name)})`))) await dragBetween(await centerOf(CHIP(name)), { x: box.left + (box.right - box.left) * fraction, y: rowY })
  }
  await mouse('mouseMoved', 5, 5)
  await sleep(SETTLE_MS)
  return { box, names }
}

async function checkNodeDrag() {
  const before = await centerOf(NODE(FIRST))
  await dragBetween(before, { x: before.x, y: before.y + NODE_SHIFT_PX })
  await pressEscape()
  const after = await centerOf(NODE(FIRST))
  check('arrastar o cartão do agente o move no canvas', after.y - before.y > NODE_SHIFT_PX / 2, { before, after })
}

async function checkMarquee() {
  const first = await rectOf(NODE(FIRST))
  const second = await rectOf(NODE(SECOND))
  const from = { x: Math.min(first.left, second.left) - MARQUEE_MARGIN_PX, y: Math.min(first.top, second.top) - MARQUEE_MARGIN_PX }
  const to = { x: Math.max(first.right, second.right) + MARQUEE_MARGIN_PX, y: Math.max(first.bottom, second.bottom) + MARQUEE_MARGIN_PX }
  const marqueeSeen = await (async () => {
    await mouse('mouseMoved', from.x, from.y)
    await mouse('mousePressed', from.x, from.y)
    for (let step = 1; step <= DRAG_STEPS; step += 1) {
      await mouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1 })
    }
    const seen = await evaluate(`Boolean(document.querySelector('[data-flow-canvas] svg rect.fill-accent[stroke-dasharray]'))`)
    await mouse('mouseReleased', to.x, to.y)
    await sleep(SETTLE_MS)
    return seen
  })()
  check('arrastar no fundo desenha o quadrado de seleção', marqueeSeen)
  check('o quadrado seleciona os dois agentes de uma vez e abre o menu organizar', await organizeMenuOpen())
  check('o quadrado some ao soltar', !(await evaluate(`Boolean(document.querySelector('[data-flow-canvas] svg rect.fill-accent[stroke-dasharray]'))`)))
  // Longe do ponto de soltura, onde o menu organizar abre e engole o clique.
  const empty = { x: from.x, y: to.y + MARQUEE_MARGIN_PX }
  await mouse('mouseMoved', empty.x, empty.y)
  await mouse('mousePressed', empty.x, empty.y)
  await mouse('mouseReleased', empty.x, empty.y)
  await sleep(SETTLE_MS)
  check('clicar no fundo limpa a seleção', !(await organizeMenuOpen()))
}

async function checkZoom(box) {
  const framed = await viewBox()
  await clickElement(`document.querySelector('[data-flow-canvas] button[aria-label=${JSON.stringify(await translate('orchestration.zoomIn'))}]')`)
  await sleep(SETTLE_MS)
  const zoomedIn = await viewBox()
  check('"+" aproxima (a janela de visão encolhe)', zoomedIn[2] < framed[2], { framed, zoomedIn })
  await clickElement(`document.querySelector('[data-flow-canvas] button[aria-label=${JSON.stringify(await translate('orchestration.zoomOut'))}]')`)
  await sleep(SETTLE_MS)
  check('"−" afasta de volta', (await viewBox())[2] > zoomedIn[2], await viewBox())
  const center = { x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2 }
  const beforeWheel = await viewBox()
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: center.x, y: center.y, deltaX: 0, deltaY: WHEEL_DELTA })
  await sleep(SETTLE_MS)
  check('a roda do mouse aproxima ancorada no cursor', (await viewBox())[2] < beforeWheel[2], { beforeWheel, after: await viewBox() })
  const beforePan = await viewBox()
  const empty = { x: box.left + 30, y: box.bottom - 30 }
  await key('keyDown', ' ', 'Space')
  await dragBetween(empty, { x: empty.x + PAN_PX, y: empty.y - PAN_PX })
  await key('keyUp', ' ', 'Space')
  const afterPan = await viewBox()
  check('espaço + arrasto move a visão (pan)', afterPan[0] !== beforePan[0] || afterPan[1] !== beforePan[1], { beforePan, afterPan })
  await clickElement(`document.querySelector('[data-flow-canvas] button[aria-label=${JSON.stringify(await translate('orchestration.recenter'))}]')`)
  await sleep(SETTLE_MS)
  const recentred = await viewBox()
  check('recentrar volta ao enquadramento inicial', recentred.every((value, index) => Math.abs(value - framed[index]) < 1), { framed, recentred })
}

async function linkFirstToSecond() {
  const first = await centerOf(NODE(FIRST))
  await mouse('mouseMoved', first.x, first.y)
  await sleep(300)
  const ports = await evaluate(`[...${NODE(FIRST)}.querySelectorAll('circle.cursor-crosshair')].map((c) => { const b = c.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })`)
  check('o mouse sobre o agente mostra as quatro bolinhas de conexão', ports.length === 4, ports)
  const right = ports.reduce((best, port) => (best === null || port.x > best.x ? port : best), null)
  await dragBetween(right, await centerOf(NODE(SECOND)))
  await sleep(SETTLE_MS)
}

async function checkBendAndToolbar() {
  await linkFirstToSecond()
  const before = await evaluate(`${SELECTED_LINE}?.getAttribute('d') ?? null`)
  check('a seta recém-criada fica selecionada', before !== null, before)
  const handle = await centerOf(`document.querySelector('[data-flow-canvas] svg circle.cursor-move')`)
  check('a seta selecionada mostra a alça de curva', handle !== null)
  if (handle) await dragBetween(handle, { x: handle.x, y: handle.y + BEND_PX })
  const after = await evaluate(`${SELECTED_LINE}?.getAttribute('d') ?? null`)
  check('arrastar a alça curva a seta', after !== null && after !== before, { before, after })
  const toolbar = await evaluate(`[...document.querySelectorAll('[data-flow-canvas] svg g[role=button][tabindex="0"] > text')].map((text) => text.textContent.trim())`)
  const expected = [await translate('orchestration.lineSync'), await translate('orchestration.lineAsync'), await translate('orchestration.removeArrow')]
  check('a barra da seta oferece síncrona, assíncrona e remover', expected.every((label) => toolbar.includes(label)), { toolbar, expected })
}

const LEGEND_KEYS = ['orchestration.lineSync', 'orchestration.lineAsync', 'orchestration.lineAuto', 'orchestration.lineCommunication']
const legendTexts = () => evaluate(`[...document.querySelectorAll('[data-flow-canvas] ul > li')].map((li) => li.textContent.trim())`)

async function checkLiveLanguage() {
  const portuguese = await legendTexts()
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const english = await legendTexts()
  const expected = await Promise.all(LEGEND_KEYS.map(translate))
  check('a legenda troca para inglês sem recarregar a página', JSON.stringify(english) === JSON.stringify(expected) && JSON.stringify(english) !== JSON.stringify(portuguese), { portuguese, english, expected })
  const remove = await translate('orchestration.removeArrow')
  check('a barra da seta selecionada também troca de idioma', await evaluate(`[...document.querySelectorAll('[data-flow-canvas] svg g[role=button] > text')].some((text) => text.textContent.trim() === ${JSON.stringify(remove)})`), remove)
  await screenshot('fluxo-en-us')
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1600, 1000)
await sleep(SETTLE_MS)
await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
const { box, names: [FIRST, SECOND] } = await openTeamFlow()
info('canvas', box)
check('os dois agentes do time estão no canvas', await evaluate(`Boolean(${NODE(FIRST)}) && Boolean(${NODE(SECOND)})`))
await screenshot('fluxo-inicial')
await checkNodeDrag()
await checkMarquee()
await checkZoom(box)
await checkBendAndToolbar()
await screenshot('fluxo-seta-curva')
await checkLiveLanguage()
const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
