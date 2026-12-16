// E2E do ajuste visual do canvas do fluxo (OG-18, revisão do usuário). Uso (via fluxo-canvas-og18c-rodar.sh): node e2e/fluxo-canvas-og18c.cdp.mjs
// App Tauri real e banco isolado; arrastar, ligar e clicar usam eventos de mouse reais do CDP.
// Cobre: sem seção "Atividade" no fluxo; sem botão "+ gateway" e gateways arrastáveis da lista; área do canvas maior;
// configuração do agente em janela (sem card lateral); fim clicável com condição e instrução.
import { selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 700
const DRAG_STEPS = 12
const MIN_AREA = 1600
// A seta recém-criada fica selecionada e a alça de curva cobre o meio dela: o clique vai a 30% do caminho.
const ARROW_CLICK_FRACTION = 0.3
const NUDGE_PX = 12

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-fluxo-canvas-og18c.md',
  title: 'OG-18 · comunicação, traço do início e fim arrastável',
  scriptName: 'fluxo-canvas-og18c.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-canvas-og18c-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const mouse = (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...extra })
const centerOf = (js) =>
  evaluate(`(() => { const e = ${js}; if (!e) return null; const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
async function dragBetween(from, to) {
  await mouse('mouseMoved', from.x, from.y)
  await mouse('mousePressed', from.x, from.y)
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    await mouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1 })
  }
  await mouse('mouseReleased', to.x, to.y)
  await sleep(400)
}
const NODE = (name) => `document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(name)}]')`
const NODES = `[...document.querySelectorAll('[data-flow-canvas] g[role=button]')]`
const CHIP = (label) => `document.querySelector('button.touch-none[aria-label=${JSON.stringify(label)}]')`

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1600, 1000)
await sleep(SETTLE_MS)
await selectBaseProject(evaluate, { composer: false })
await navigate('mapa')
await sleep(SETTLE_MS * 2)
await clickElement(`document.querySelector('section ul > li button')`)
await sleep(SETTLE_MS * 2)

const box = await evaluate(`(() => { const r = document.querySelector('[data-flow-canvas] svg[role=group]').getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height } })()`)
const ROW_Y = box.y + box.h * 0.4
for (const [name, fx] of [['Kairo', 0.12], ['Oracle', 0.85]]) {
  if ((await evaluate(`Boolean(${NODE(name)})`)) === false) {
    await dragBetween(await centerOf(CHIP(name)), { x: box.x + box.w * fx, y: ROW_Y })
  }
}
const both = await evaluate(`Boolean(${NODE('Kairo')}) && Boolean(${NODE('Oracle')})`)
check('Kairo e Oracle estão no canvas', both)
await screenshot('a-agentes')

// a posição automática pode deixar os cartões encostados: afasta o Oracle arrastando pelo corpo do cartão
const CARD = (name) => `${NODE(name)}.querySelector('rect')`
const kRect = await evaluate(`(() => { const b = ${CARD('Kairo')}.getBoundingClientRect(); return { right: b.right, y: b.top + b.height / 2 } })()`)
const oRect = await evaluate(`(() => { const b = ${CARD('Oracle')}.getBoundingClientRect(); return { left: b.left, x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
info('cartões', { kRect, oRect })
if (oRect.left < kRect.right + 80) await dragBetween({ x: oRect.x, y: oRect.y }, { x: oRect.x + 330, y: kRect.y })
await mouse('mouseMoved', 5, 5)
await sleep(SETTLE_MS)
// 9) Alt+arrasto de Kairo até Oracle (mesma linha) cria a comunicação
const kairo = await centerOf(NODE('Kairo'))
await mouse('mouseMoved', kairo.x, kairo.y)
await sleep(300)
const ports = await evaluate(`[...${NODE('Kairo')}.querySelectorAll('circle.cursor-crosshair')].map((c) => { const b = c.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })`)
const oracle = await centerOf(NODE('Oracle'))
info('portas', ports)
info('oracle', oracle)
const side = ports.reduce((best, p) => (best === null || p.x > best.x ? p : best), null)
const ALT = 1
await mouse('mouseMoved', side.x, side.y, { modifiers: ALT })
await mouse('mousePressed', side.x, side.y, { modifiers: ALT })
info('após pressionar', await evaluate(`({ preview: [...document.querySelectorAll('[data-flow-canvas] path')].some((p) => p.getAttribute('stroke-dasharray')), alt: window.__alt ?? null })`))
for (let step = 1; step <= DRAG_STEPS; step += 1) {
  await mouse('mouseMoved', side.x + ((oracle.x - side.x) * step) / DRAG_STEPS, side.y + ((oracle.y - side.y) * step) / DRAG_STEPS, { buttons: 1, modifiers: ALT })
}
info('antes de soltar', await evaluate(`[...document.querySelectorAll('[data-flow-canvas] path')].filter((p) => p.getAttribute('stroke-dasharray')).map((p) => p.getAttribute('d'))`))
await mouse('mouseReleased', oracle.x, oracle.y, { modifiers: ALT })
await sleep(SETTLE_MS)
const dbg = await evaluate(`({ hint: document.body.innerText.includes('mesma linha'), dashes: [...document.querySelectorAll('[data-flow-canvas] g > path')].map((p) => p.getAttribute('stroke-dasharray')) })`)
info('depois do Alt+arrasto', dbg)
const comm = await evaluate(`({ dotted: [...document.querySelectorAll('[data-flow-canvas] g > path')].some((p) => p.getAttribute('stroke-dasharray') === '2 3'), label: [...document.querySelectorAll('[data-flow-canvas] text')].some((t) => t.textContent.trim() === 'comunica') })`)
check('(9) Alt+arrasto Kairo → Oracle na mesma linha cria a linha "comunica"', comm.dotted && comm.label, comm)
await screenshot('b-comunicacao')
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await sleep(SETTLE_MS)

// liga o início ao primeiro agente (líder)
const startAt = await centerOf(`document.querySelector('[data-flow-canvas] g[aria-label="Início"]')`)
await mouse('mouseMoved', startAt.x, startAt.y)
await sleep(300)
const startPort = await evaluate(`(() => { const c = document.querySelector('[data-flow-canvas] g[aria-label="Início"] circle.cursor-crosshair'); if (!c) return null; const b = c.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
info('porta do início', startPort)
const leaderAt = await centerOf(NODE('Axiom'))
if (startPort) await dragBetween(startPort, leaderAt)
await mouse('mouseMoved', 5, 5)
await sleep(SETTLE_MS)
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await sleep(SETTLE_MS)
// 6) traço do início (cheio, cor do texto) com o líder ligado
const start = await evaluate(`(() => { const p = [...document.querySelectorAll('[data-flow-canvas] g > path[marker-end]')].find((x) => x.classList.contains('stroke-ink')); return p ? { dash: p.getAttribute('stroke-dasharray'), width: p.getAttribute('stroke-width') } : null })()`)
check('(6) a linha do início/fim tem traço próprio (cheio, na cor do texto)', start !== null && !start.dash, start)
await screenshot('c-traco-inicio')

// 7) o fim pode ser arrastado livremente, inclusive além dos gateways
const endBefore = await centerOf(`document.querySelector('[data-flow-canvas] g[aria-label="Fim"]')`)
const gate = await centerOf(`document.querySelector('[data-flow-canvas] g[role=button][aria-label="Gateway exclusivo"], [data-flow-canvas] g[role=button][aria-label="Gateway paralelo"]')`)
const target = { x: Math.min(box.x + box.w - 60, (gate?.x ?? endBefore.x) + 200), y: Math.min(box.y + box.h - 40, (gate?.y ?? endBefore.y) + 150) }
await dragBetween(endBefore, target)
const endAfter = await centerOf(`document.querySelector('[data-flow-canvas] g[aria-label="Fim"]')`)
const moved = Math.hypot(endAfter.x - endBefore.x, endAfter.y - endBefore.y)
check('(7) o fim foi arrastado para outra posição do canvas', moved > 40, { endBefore, endAfter, moved })
await screenshot('d-fim-arrastado')

cdp.close()
process.exit(run.report())
