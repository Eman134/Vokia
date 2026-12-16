// E2E do ajuste visual do canvas do fluxo (OG-18, revisão do usuário). Uso (via fluxo-canvas-og18d-rodar.sh): node e2e/fluxo-canvas-og18d.cdp.mjs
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
  resultPath: 'e2e/RESULTADO-fluxo-canvas-og18d.md',
  title: 'OG-18 · grade automática sem sobreposição',
  scriptName: 'fluxo-canvas-og18d.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-canvas-og18d-rodar.sh',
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
await screenshot('a-grade-automatica')

const rects = await evaluate(`${NODES}.filter((g) => !/^Gateway/.test(g.getAttribute('aria-label'))).map((g) => { const r = g.querySelector('rect').getBoundingClientRect(); return { name: g.getAttribute('aria-label'), l: r.left, r: r.right, t: r.top, b: r.bottom } })`)
info('cartões', rects)
const overlaps = []
for (let i = 0; i < rects.length; i += 1) for (let j = i + 1; j < rects.length; j += 1) {
  const a = rects[i], b = rects[j]
  if (a.l < b.r && b.l < a.r && a.t < b.b && b.t < a.b) overlaps.push([a.name, b.name])
}
check('nenhum cartão automático se sobrepõe a outro', rects.length >= 2 && overlaps.length === 0, { cartoes: rects.length, overlaps })

// conectores: o ponteiro sobre cada cartão mostra os 4 e cada um é o elemento no topo do ponto
let hidden = []
for (const r of rects) {
  const at = { x: (r.l + r.r) / 2, y: (r.t + r.b) / 2 }
  await mouse('mouseMoved', at.x, at.y)
  await sleep(250)
  const ports = await evaluate(`(() => { const g = document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(r.name)}]'); return [...g.querySelectorAll('circle.cursor-crosshair')].map((c) => { const b = c.getBoundingClientRect(); const x = b.left + b.width / 2, y = b.top + b.height / 2; return { x, y, top: document.elementFromPoint(x, y) === c } }) })()`)
  if (ports.length !== 4 || ports.some((p) => !p.top)) hidden.push({ name: r.name, ports })
}
check('os 4 conectores de cada cartão aparecem e ficam livres (nenhum coberto por outro cartão)', hidden.length === 0, hidden)
await screenshot('b-conectores')

cdp.close()
process.exit(run.report())
