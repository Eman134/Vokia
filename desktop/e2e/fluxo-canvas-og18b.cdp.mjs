// E2E do ajuste visual do canvas do fluxo (OG-18, revisão do usuário). Uso (via fluxo-canvas-og18b-rodar.sh): node e2e/fluxo-canvas-og18b.cdp.mjs
// App Tauri real e banco isolado; arrastar, ligar e clicar usam eventos de mouse reais do CDP.
// Cobre: sem seção "Atividade" no fluxo; sem botão "+ gateway" e gateways arrastáveis da lista; área do canvas maior;
// configuração do agente em janela (sem card lateral); fim clicável com condição e instrução.
import { selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 700
const DRAG_STEPS = 12
const MIN_AREA = 1600
// A seta recém-criada fica selecionada e a alça de curva cobre o meio dela; outras linhas podem cruzá-la. O clique usa o primeiro ponto do caminho em que o elemento é a própria seta.
const ARROW_CLICK_FRACTIONS = [0.3, 0.25, 0.35, 0.2, 0.4, 0.7, 0.6, 0.15, 0.8]
const NUDGE_PX = 12

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-fluxo-canvas-og18b.md',
  title: 'OG-18 · canvas do fluxo (revisão do usuário)',
  scriptName: 'fluxo-canvas-og18b.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-canvas-og18b-rodar.sh',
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

// abre o primeiro time da lista
await clickElement(`document.querySelector('section ul > li button')`)
await sleep(SETTLE_MS * 2)
const opened = await evaluate(`Boolean(document.querySelector('[data-flow-canvas]'))`)
check('o fluxo do time abre com o canvas', opened)
await screenshot('a-fluxo-aberto')

// 1) sem a seção Atividade
const hasActivity = await evaluate(`[...document.querySelectorAll('h3')].some((h) => h.textContent.trim() === 'Atividade')`)
check('(10) a tela do fluxo não tem a seção "Atividade"', hasActivity === false, { hasActivity })

// 2) sem botão "+ gateway"; gateways na lista de arrastar
const noButton = await evaluate(`![...document.querySelectorAll('button')].some((b) => b.textContent.trim() === '+ gateway')`)
const chips = await evaluate(`({ parallel: Boolean(${CHIP('Gateway paralelo')}), exclusive: Boolean(${CHIP('Gateway exclusivo')}) })`)
check('(1) não há botão "+ gateway"', noButton)
check('(1) os gateways paralelo e exclusivo estão na lista de elementos, junto dos agentes', chips.parallel && chips.exclusive, chips)
const before = await evaluate(`${NODES}.length`)
const canvasBox = await evaluate(`(() => { const r = document.querySelector('[data-flow-canvas] svg[role=group]').getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height } })()`)
await dragBetween(await centerOf(CHIP('Gateway exclusivo')), { x: canvasBox.x + canvasBox.w * 0.8, y: canvasBox.y + canvasBox.h * 0.45 })
const afterDrop = await evaluate(`({ count: ${NODES}.length, gateway: Boolean(document.querySelector('[data-flow-canvas] g[role=button][aria-label="Gateway exclusivo"]')) })`)
check('(1) arrastar o gateway da lista até o canvas cria o gateway', afterDrop.gateway && afterDrop.count === before + 1, { before, ...afterDrop })
await screenshot('b-gateway-solto')

// 4) área maior do canvas
const area = await evaluate(`Number(document.querySelector('[data-flow-canvas] svg[role=group] rect')?.getAttribute('width'))`)
check(`(2) a área do canvas tem ao menos ${MIN_AREA} unidades por lado (era 640)`, area >= MIN_AREA, { area })

// 5) configuração do agente em janela, sem card lateral
const agentName = await evaluate(`${NODES}.find((g) => g.getAttribute('aria-label') !== 'Gateway exclusivo' && g.getAttribute('aria-label') !== 'Gateway paralelo')?.getAttribute('aria-label') ?? null`)
if (agentName === null) {
  info('time sem agentes no fluxo: item 5 verificado só pela ausência do card lateral')
} else {
  await clickElement(`document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(agentName)}]')`)
  await sleep(SETTLE_MS)
  const modal = await evaluate(`({ dialog: Boolean(document.querySelector('[role=dialog] textarea')), aside: Boolean(document.querySelector('aside')) })`)
  check('(3) clicar no agente abre a configuração em janela (diálogo) e não há card lateral', modal.dialog && !modal.aside, modal)
  await screenshot('c-configuracao-em-janela')
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
  check('(3) Esc fecha a janela', (await evaluate(`Boolean(document.querySelector('[role=dialog]'))`)) === false)

  // 7) ligar o agente ao fim e abrir a janela do fim
  const node = `document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(agentName)}]')`
  const at = await centerOf(node)
  await mouse('mouseMoved', at.x, at.y)
  await sleep(300)
  const ports = await evaluate(`[...${node}.querySelectorAll('circle.cursor-crosshair')].map((c) => { const b = c.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })`)
  const endAt = await centerOf(`document.querySelector('[data-flow-canvas] g[aria-label="Fim"]')`)
  if (ports.length === 4 && endAt) {
    await dragBetween(ports[2], endAt)
    await mouse('mouseMoved', 5, 5)
    await sleep(SETTLE_MS)
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
    await sleep(SETTLE_MS)
  }
  await mouse('mouseMoved', endAt.x, endAt.y)
  await mouse('mousePressed', endAt.x, endAt.y)
  await mouse('mouseReleased', endAt.x, endAt.y)
  await sleep(SETTLE_MS)
  const endDialog = await evaluate(`(() => { const d = document.querySelector('[role=dialog]'); return d ? { title: d.querySelector('h3')?.textContent.trim(), select: Boolean(d.querySelector('select')), instruction: Boolean(d.querySelector('textarea')) } : null })()`)
  check('(4) clicar no fim abre a janela com a condição (evento) e a instrução de como o agente chega ao fim', endDialog !== null && endDialog.title === 'Como chega ao fim' && endDialog.select && endDialog.instruction, endDialog)
  await screenshot('d-fim-com-condicao-e-instrucao')
}

// itens 5 a 10 do pedido da OG-18: erro de conexão, traço do início/fim, popover da seta, seta assíncrona, comunicação e Atividade
const ESC = async () => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}
const ALT = 1
const altMouse = (type, x, y, extra = {}) => mouse(type, x, y, { modifiers: ALT, ...extra })
async function altDrag(from, to) {
  await altMouse('mouseMoved', from.x, from.y)
  await altMouse('mousePressed', from.x, from.y)
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    await altMouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1 })
  }
  await altMouse('mouseReleased', to.x, to.y)
  await sleep(SETTLE_MS)
}
const NODE_BY_NAME = (name) => `document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(name)}]')`
const AGENTS = `${NODES}.map((g) => g.getAttribute('aria-label')).filter((name) => !name.startsWith('Gateway'))`
async function portsOf(name) {
  const at = await centerOf(NODE_BY_NAME(name))
  await mouse('mouseMoved', at.x, at.y)
  await sleep(300)
  const ports = await evaluate(`[...${NODE_BY_NAME(name)}.querySelectorAll('circle.cursor-crosshair')].map((c) => { const b = c.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })`)
  return { at, bottom: ports.reduce((low, port) => (port.y > low.y ? port : low)), left: ports.reduce((far, port) => (port.x < far.x ? port : far)), right: ports.reduce((far, port) => (port.x > far.x ? port : far)) }
}
const dialogText = () => evaluate(`document.querySelector('[role=dialog]')?.innerText.replace(/\\s+/g, ' ') ?? null`)
const ROW_TOLERANCE = 20

await ESC()

// (5) erro de conexão: o gateway solto, sem ligações, fica no token de erro e a mensagem sai no hover (<title>)
const gatewayProblem = await evaluate(`(() => { const g = document.querySelector('[data-flow-canvas] g[role=button][aria-label="Gateway exclusivo"]'); return g ? { title: g.querySelector('title')?.textContent.trim() ?? null, danger: [...g.querySelectorAll('[class]')].some((e) => String(e.getAttribute('class')).includes('danger')) } : null })()`)
check('(5) gateway sem ligações aparece com o token de erro e a mensagem de conexão no hover (title)', gatewayProblem !== null && gatewayProblem.danger === true && Boolean(gatewayProblem.title), gatewayProblem)
await screenshot('e-erro-de-conexao')

const agents = await evaluate(AGENTS)
const positions = []
for (const name of agents) positions.push({ name, ...(await centerOf(NODE_BY_NAME(name))) })
const sameRow = positions.flatMap((a, i) => positions.slice(i + 1).filter((b) => Math.abs(a.y - b.y) <= ROW_TOLERANCE).map((b) => [a.name, b.name]))
const otherRow = positions.flatMap((a, i) => positions.slice(i + 1).filter((b) => Math.abs(a.y - b.y) > ROW_TOLERANCE * 3).map((b) => [a.name, b.name]))
info('agentes e pares', { agents, sameRow: sameRow.slice(0, 3), otherRow: otherRow.slice(0, 3) })

// (7) e (8): seta entre dois agentes de linhas diferentes; o popover abre com a linha selecionada
const [arrowFrom, arrowTo] = otherRow.find(([a, b]) => a !== agentName && b !== agentName) ?? otherRow[0] ?? []
const REGULAR_ARROW = `[...document.querySelectorAll('[data-flow-canvas] path[marker-end="url(#flow-arrowhead)"]')]`
const regularBefore = await evaluate(`${REGULAR_ARROW}.length`)
if (arrowFrom) {
  const from = await portsOf(arrowFrom)
  await dragBetween(from.bottom, await centerOf(NODE_BY_NAME(arrowTo)))
}
const arrowMiddle = await evaluate(`(() => { const p = ${REGULAR_ARROW}[0]?.previousElementSibling; if (!p) return null; const c = p.getScreenCTM(); for (const fraction of ${JSON.stringify(ARROW_CLICK_FRACTIONS)}) { const m = p.getPointAtLength(p.getTotalLength() * fraction); const point = { x: m.x * c.a + c.e, y: m.y * c.d + c.f }; if (document.elementFromPoint(point.x, point.y) === p) return point } return null })()`)
const openedOnCreate = (await dialogText()) !== null
if (arrowMiddle) {
  await mouse('mouseMoved', arrowMiddle.x, arrowMiddle.y)
  await mouse('mousePressed', arrowMiddle.x, arrowMiddle.y)
  await mouse('mouseReleased', arrowMiddle.x, arrowMiddle.y)
  await sleep(SETTLE_MS)
}
info('popover ao criar a seta (sem clicar nela)', { openedOnCreate })
const popover = await dialogText()
check('(7) clicar na seta abre o popover com o tipo de linha, a ação e o limite de turnos', popover !== null && popover.includes('Tipo de linha') && popover.includes('Ação') && popover.includes('Limite de turnos'), popover)
await screenshot('f-popover-da-seta')
await clickElement(`[...document.querySelectorAll('[role=dialog] button')].find((b) => b.textContent.trim() === 'Assíncrona')`)
await sleep(SETTLE_MS)
await ESC()
const asyncArrow = await evaluate(`(() => { const lines = ${REGULAR_ARROW}.map((p) => ({ dash: p.getAttribute('stroke-dasharray') })); return { total: lines.length, dashed: lines.filter((l) => l.dash === '6 4').length } })()`)
check('(8) trocar o tipo da seta para Assíncrona a deixa tracejada (6 4)', asyncArrow.total === regularBefore + 1 && asyncArrow.dashed >= 1, { regularBefore, ...asyncArrow })
await screenshot('g-seta-assincrona')

// (6) fim com traço diferente das demais linhas (tinta e espessura maiores)
const strokes = await evaluate(`(() => {
  const read = (p) => ({ width: Number(p.getAttribute('stroke-width')), ink: String(p.getAttribute('class')).includes('stroke-ink') })
  return { endpoint: [...document.querySelectorAll('[data-flow-canvas] path[marker-end="url(#flow-arrowhead-ink)"]')].map(read), regular: ${REGULAR_ARROW}.map(read) }
})()`)
check('(6) a linha do fim é mais grossa e na cor da tinta, diferente das setas entre agentes', strokes.endpoint.length >= 1 && strokes.regular.length >= 1 && strokes.endpoint.every((e) => e.ink && strokes.regular.every((r) => !r.ink && e.width > r.width)), strokes)

// (9) comunicação (Alt+arrasto): só entre agentes da mesma linha
const COMMUNICATION = `[...document.querySelectorAll('[data-flow-canvas] path[stroke-dasharray="2 3"]')]`
const commBefore = await evaluate(`${COMMUNICATION}.length`)
if (otherRow.length > 0) {
  const [a, b] = otherRow[0]
  const from = await portsOf(a)
  const target = await centerOf(NODE_BY_NAME(b))
  await altDrag(target.x > from.at.x ? from.right : from.left, target)
  const refused = await evaluate(`({ lines: ${COMMUNICATION}.length, hint: document.body.innerText.includes('Comunicação só entre agentes da mesma linha.'), dialog: Boolean(document.querySelector('[role=dialog]')) })`)
  check('(9) Alt+arrasto entre agentes de linhas diferentes não cria a linha e mostra a dica', refused.lines === commBefore && refused.hint === true && refused.dialog === false, { commBefore, ...refused, par: [a, b] })
  await screenshot('h-comunicacao-recusada')
} else {
  check('(9) existe um par de agentes em linhas diferentes para a recusa da comunicação', false, { agentes: positions })
}
if (sameRow.length > 0) {
  const [a, b] = sameRow[0]
  const from = await portsOf(a)
  const target = await centerOf(NODE_BY_NAME(b))
  await altDrag(target.x > from.at.x ? from.right : from.left, target)
  const created = await evaluate(`({ lines: ${COMMUNICATION}.length, label: [...document.querySelectorAll('[data-flow-canvas] text')].some((t) => t.textContent.trim() === 'comunica') })`)
  check('(9) Alt+arrasto entre agentes da mesma linha cria a linha de comunicação (pontilhada 2 3, rótulo "comunica")', created.lines === commBefore + 1 && created.label === true, { commBefore, ...created, par: [a, b] })
  await screenshot('i-comunicacao-criada')
  await ESC()
  if (created.lines === commBefore) {
    // Mesmo par depois de o usuário mover os dois agentes (posição gravada no rascunho, mesma altura): separa "posição automática" de "regra".
    for (const name of [a, b]) {
      const at = await centerOf(NODE_BY_NAME(name))
      await dragBetween(at, { x: at.x, y: at.y + NUDGE_PX })
    }
    const nudgedFrom = await portsOf(a)
    const nudgedTarget = await centerOf(NODE_BY_NAME(b))
    await altDrag(nudgedTarget.x > nudgedFrom.at.x ? nudgedFrom.right : nudgedFrom.left, nudgedTarget)
    const nudged = await evaluate(`({ lines: ${COMMUNICATION}.length, label: [...document.querySelectorAll('[data-flow-canvas] text')].some((t) => t.textContent.trim() === 'comunica') })`)
    check('(9) o mesmo par, depois de movido pelo usuário (posição gravada), aceita a comunicação', nudged.lines === commBefore + 1 && nudged.label === true, { commBefore, ...nudged, par: [a, b] })
    await screenshot('i2-comunicacao-apos-mover')
    await ESC()
  }
} else {
  check('(9) existe um par de agentes na mesma linha para a comunicação', false, { agentes: positions })
}

// (10) a seção Atividade fica fora do canvas: ausente no fluxo (conferido no início) e presente na lista de times
await clickElement(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Times')`)
await sleep(SETTLE_MS)
const DISCARD = `[...document.querySelectorAll('[role=dialog] button')].find((b) => b.textContent.trim() === 'Descartar')`
if (await evaluate(`Boolean(${DISCARD})`)) {
  await clickElement(DISCARD)
  await sleep(SETTLE_MS)
}
const activity = await evaluate(`(() => { const h = [...document.querySelectorAll('h3')].find((e) => e.textContent.trim() === 'Atividade'); return { onList: Boolean(h), insideCanvas: Boolean(h?.closest('[data-flow-canvas]')), canvasOnPage: Boolean(document.querySelector('[data-flow-canvas]')) } })()`)
check('(10) a seção Atividade aparece na lista de times, fora do canvas do fluxo (que não a mostra)', activity.onList === true && activity.insideCanvas === false && activity.canvasOnPage === false && hasActivity === false, { ...activity, hasActivity })
await screenshot('j-atividade-na-lista')

cdp.close()
process.exit(run.report())
