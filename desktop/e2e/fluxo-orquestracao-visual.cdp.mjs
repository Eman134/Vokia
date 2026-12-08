// E2E visual da VIS-2 (Fluxo de Orquestração). Uso (via fluxo-orquestracao-visual-rodar.sh): node e2e/fluxo-orquestracao-visual.cdp.mjs
// App Tauri real e banco isolado. Começa SEM projeto selecionado (a orquestração é global: a lista de times abre sem aviso), depois usa o projeto de base. Agentes vêm do elenco real; arrastar, ligar e clicar usam
// eventos de mouse reais do CDP (Input.dispatchMouseEvent).
// Página de times: lista, criar e editar pelos modais, selecionar, remover pelo menu ⋮ com confirmação e estado vazio.
// Formas de falha cobertas: nome/subtítulo/h2 errados, fluxo vazio sem retângulo tracejado, início/fim ausentes, arraste que não cria o nó,
// líder ausente ou duplicado, seta que não nasce ou não some, painel aberto sem seleção, canvas mais estreito que a área, rolagem em 375 px.
import { selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const OUT_DIR = process.env.OUT_DIR
const DESKTOP_WIDTH = 1440
const DESKTOP_HEIGHT = 900
const PHONE_WIDTH = 375
const PHONE_HEIGHT = 800
const SETTLE_MS = 600
const DRAG_STEPS = 12
const PAGE_TITLE = 'Fluxo de orquestração'
const LIST_TITLE = 'Times'
const NO_PROJECT_TEXT = 'Selecione um projeto'
const NO_TEAMS_TEXT = 'Nenhum time ainda.'
const TEAM_ALPHA = 'Time Alfa'
const TEAM_BETA = 'Time Beta'
const TEAM_GAMMA = 'Time Gama'
const TEAM_DELTA = 'Time Delta'
const FILL_TOLERANCE_PX = 2

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-fluxo-orquestracao-visual.md',
  title: 'VIS-2 · Fluxo de Orquestração (visual)',
  scriptName: 'fluxo-orquestracao-visual.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-orquestracao-visual-rodar.sh',
})
const { cdp, check, unverified, info, navigate, viewport, buttonByLabel, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const mouse = (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...extra })
const centerOf = (js, scroll = true) =>
  evaluate(`(() => { const e = ${js}; if (!e) return null; if (${scroll}) e.scrollIntoView({ block: 'center', inline: 'center' }); const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
async function dragBetween(from, to) {
  await mouse('mouseMoved', from.x, from.y)
  await mouse('mousePressed', from.x, from.y)
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    await mouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1 })
  }
  await mouse('mouseReleased', to.x, to.y)
  await sleep(300)
}
const NODE = (name) => `document.querySelector('[data-flow-canvas] g[role=button][aria-label=${JSON.stringify(name)}]')`
const CHIP = (name) => `document.querySelector('button.touch-none[aria-label=${JSON.stringify(name)}]')`
const nodeNames = () => evaluate(`[...document.querySelectorAll('[data-flow-canvas] g[role=button]')].map((g) => g.getAttribute('aria-label')).filter((n) => n !== 'Remover seta')`)
const canvasPoint = (dx, dy) => evaluate(`(() => { const r = document.querySelector('[data-flow-canvas]').getBoundingClientRect(); return { x: r.left + r.width / 2 + ${dx}, y: r.top + ${dy} } })()`)
// Seta manual = linha sem tracejado; as automáticas (início, fim, líder) são tracejadas.
const SOLID_ARROWS = `[...document.querySelectorAll('[data-flow-canvas] g > path[marker-end]')].filter((p) => !p.getAttribute('stroke-dasharray'))`
const solidArrows = () => evaluate(`${SOLID_ARROWS}.length`)
const ROW = (team) => `[...document.querySelectorAll('section ul > li')].find((li) => li.querySelector('button')?.textContent.trim() === ${JSON.stringify(team)})`
const TEAM_MENU_BUTTON = (team) => `(${ROW(team)})?.querySelector('[data-team-menu] button')`
const MENU_ITEM = (label) => `[...document.querySelectorAll('[role=menu] [role=menuitem]')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const DIALOG_BUTTON = (label) => `[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const teamNames = () => evaluate(`[...document.querySelectorAll('section ul > li')].map((li) => li.querySelector('button')?.textContent.trim())`)
async function typeInto(inputJs, value) {
  await clickElement(inputJs)
  await evaluate(`(${inputJs}).select()`)
  await send('Input.insertText', { text: value })
  await sleep(150)
}
const DIALOG = `document.querySelector('[role=dialog]')`
const DIALOG_INPUT = `document.querySelector('[role=dialog] input')`
const NEW_TEAM_LABEL = 'Novo time'
const EDIT_TEAM_LABEL = 'Editar time'
const SAVE_LABEL = 'Salvar'
const CANCEL_LABEL = 'Cancelar'
const REMOVE_LABEL = 'Remover'
const openTeamMenu = async (team, item) => {
  await clickElement(TEAM_MENU_BUTTON(team))
  await sleep(200)
  await clickElement(MENU_ITEM(item))
  await sleep(300)
}
async function createTeam(name) {
  await clickElement(DIALOG_BUTTON(NEW_TEAM_LABEL))
  await sleep(300)
  await typeInto(DIALOG_INPUT, name)
  await clickElement(DIALOG_BUTTON(SAVE_LABEL))
  await sleep(SETTLE_MS)
}
const panelOpen = () => evaluate(`document.querySelectorAll('aside textarea').length > 0`)

await cdp.connect()
await cdp.waitForAppMount()
await viewport(DESKTOP_WIDTH, DESKTOP_HEIGHT)
await sleep(SETTLE_MS)

// ---------- sem projeto ----------
const selected = await evaluate(`${STORE('projects')}.selected?.name ?? null`)
await navigate('projetos')
await sleep(SETTLE_MS)
await clickElement(buttonByLabel(PAGE_TITLE))
await sleep(SETTLE_MS * 1.5)
check(`(a) clique real no trilho "${PAGE_TITLE}" abre a página`, (await evaluate(`${STORE('navigation')}.page`)) === 'mapa')
const noProject = await evaluate(`({ h1: document.querySelector('h1')?.textContent.trim(), text: document.body.innerText.includes(${JSON.stringify(NO_PROJECT_TEXT)}), canvas: Boolean(document.querySelector('[data-flow-canvas]')) })`)
check('(sem projeto) a orquestração é global: sem projeto selecionado a página abre na lista de times, sem aviso de selecionar projeto', selected === null && noProject.h1 === LIST_TITLE && !noProject.text && !noProject.canvas, { selected, ...noProject })
await screenshot('b-sem-projeto-1440')

// ---------- lista de times ----------
await selectBaseProject(evaluate)
await navigate('mapa')
await sleep(SETTLE_MS * 1.5)
const listHead = await evaluate(`(() => {
  const headings = [...document.querySelectorAll('h1,h2,h3,h4')].map((h) => h.tagName + ':' + h.textContent.trim())
  const h1 = document.querySelector('h1')
  const header = h1?.closest('header') ?? h1?.parentElement
  return { headings, paragraphs: header ? [...header.querySelectorAll('p')].map((p) => p.textContent.trim()) : null }
})()`)
check(`(a) título da lista de times é "${LIST_TITLE}"`, listHead.headings.includes(`H1:${LIST_TITLE}`), listHead)
check('(a) sem subtítulo no cabeçalho da lista', listHead.paragraphs !== null && listHead.paragraphs.length === 0, listHead)

// estado vazio: remove pela tela os times que já existirem (sem agentes)
const initialTeams = await teamNames()
info('times iniciais', initialTeams)
const removable = []
for (const name of initialTeams) {
  removable.push(name)
  await openTeamMenu(name, REMOVE_LABEL)
  await clickElement(DIALOG_BUTTON(REMOVE_LABEL))
  await sleep(SETTLE_MS)
}
const emptyState = await evaluate(`({ text: document.body.innerText.includes(${JSON.stringify(NO_TEAMS_TEXT)}), items: document.querySelectorAll('section ul > li').length })`)
await clickElement(DIALOG_BUTTON(NEW_TEAM_LABEL))
await sleep(300)
const createDisabled = await evaluate(`${DIALOG_BUTTON(SAVE_LABEL)}.disabled`)
await clickElement(DIALOG_BUTTON(CANCEL_LABEL))
await sleep(300)
const seededWithAgents = (await teamNames()).length > 0
check('(criar) botão Salvar do modal "Novo time" travado com o nome vazio', createDisabled === true, { createDisabled })
if (seededWithAgents) {
  unverified('(estado vazio) lista sem times mostra "Nenhum time ainda."', `o banco novo já traz o time padrão ${JSON.stringify(await teamNames())} com agentes e a tela não tem como tirá-los (decisão do Maestro: pendência do backend)`)
} else {
  check('(estado vazio) sem times mostra "Nenhum time ainda."', emptyState.text && emptyState.items === 0, emptyState)
}
await screenshot('lista-vazia-1440')

await createTeam(TEAM_ALPHA)
check('(criar) criar time pelo modal mostra o time na lista e fecha o modal', (await teamNames()).includes(TEAM_ALPHA) && (await evaluate(`Boolean(${DIALOG})`)) === false, await teamNames())

await openTeamMenu(TEAM_ALPHA, EDIT_TEAM_LABEL)
await typeInto(DIALOG_INPUT, TEAM_BETA)
await clickElement(DIALOG_BUTTON(SAVE_LABEL))
await sleep(SETTLE_MS)
const renamed = await teamNames()
check('(editar) renomear troca o nome do time na lista', renamed.includes(TEAM_BETA) && !renamed.includes(TEAM_ALPHA), renamed)
await openTeamMenu(TEAM_BETA, EDIT_TEAM_LABEL)
await clickElement(DIALOG_BUTTON(CANCEL_LABEL))
await sleep(300)
check('(editar) Cancelar mantém o nome', (await teamNames()).includes(TEAM_BETA), await teamNames())

await createTeam(TEAM_GAMMA)
await createTeam(TEAM_DELTA)
await openTeamMenu(TEAM_GAMMA, REMOVE_LABEL)
const asking = await evaluate(`Boolean(${DIALOG})`)
await clickElement(DIALOG_BUTTON(REMOVE_LABEL))
await sleep(SETTLE_MS)
check('(remover) pelo menu ⋮: pede confirmação no modal e o time some da lista', asking && !(await teamNames()).includes(TEAM_GAMMA), await teamNames())

await clickElement(`(${ROW(TEAM_DELTA)}).querySelector('button')`)
await sleep(SETTLE_MS * 1.5)
const opened = await evaluate(`({ h1: document.querySelector('h1')?.textContent.trim(), h2: document.querySelector('h2')?.textContent.trim(), back: [...document.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Times'), canvas: Boolean(document.querySelector('[data-flow-canvas]')) })`)
check('(selecionar) clicar no time abre o fluxo dele, com o nome do time e o botão Times', opened.canvas && opened.h2 === TEAM_DELTA && opened.back, opened)
check(`(a) página do fluxo do time mantém "${PAGE_TITLE}" no cabeçalho`, opened.h1 === PAGE_TITLE, opened)
const head = await evaluate(`(() => {
  const headings = [...document.querySelectorAll('h1,h2,h3,h4')].map((h) => h.tagName + ':' + h.textContent.trim())
  const h1 = document.querySelector('h1')
  const header = h1?.closest('header') ?? h1?.parentElement
  return { headings, paragraphs: header ? [...header.querySelectorAll('p')].map((p) => p.textContent.trim()) : null }
})()`)
check('(a) fluxo: sem subtítulo no cabeçalho', head.paragraphs !== null && head.paragraphs.length === 0, head)
check('(a) fluxo: sem h2/h3 repetindo o título da página', !head.headings.some((h) => new RegExp(`^H[23]:${PAGE_TITLE}$`).test(h)), head.headings)

// (c) fluxo vazio
const emptyFlow = await evaluate(`(() => {
  const hint = [...document.querySelectorAll('*')].find((e) => e.children.length === 0 && /Arraste um agente/.test(e.textContent))
  if (!hint) return { hint: false }
  const box = Boolean(hint.closest('g[role=img]')?.querySelector('rect'))
  return { hint: true, text: hint.textContent.trim(), box }
})()`)
check('(c) fluxo vazio mostra o quadro com o texto de arraste', emptyFlow.hint && emptyFlow.box, emptyFlow)
await screenshot('a-c-pagina-vazia-1440')

// (d) início e fim
const ends = await evaluate(`({ start: Boolean(document.querySelector('[data-flow-canvas] [aria-label="Início"]')), end: Boolean(document.querySelector('[data-flow-canvas] [aria-label="Fim"]')), startTop: document.querySelector('[data-flow-canvas] [aria-label="Início"]')?.getBoundingClientRect().top, endTop: document.querySelector('[data-flow-canvas] [aria-label="Fim"]')?.getBoundingClientRect().top })`)
check('(d) bolinhas de início (topo) e fim (embaixo)', ends.start && ends.end && ends.startTop < ends.endTop, ends)

// (i) largura do canvas
const width = await evaluate(`(() => {
  const container = document.querySelector('[data-flow-canvas]')
  const column = container.parentElement.getBoundingClientRect()
  return { container: container.getBoundingClientRect().width, svg: container.querySelector('svg[role=group]').getBoundingClientRect().width, column: column.width }
})()`)
check('(i) canvas ocupa a largura disponível em 1440 px', width.svg >= width.container - FILL_TOLERANCE_PX && width.container >= width.column - FILL_TOLERANCE_PX, width)

// (e) arrastar agentes do elenco
const roster = await evaluate(`[...document.querySelectorAll('button.touch-none')].map((b) => b.getAttribute('aria-label'))`)
info('elenco', roster)
if (roster.length < 3) {
  unverified('(e) arrastar agente da lista para o fluxo', `elenco real com ${roster.length} agentes (preciso de 3)`)
  cdp.close()
  process.exit(run.report())
}
const [first, second, third] = roster
await dragBetween(await centerOf(CHIP(first)), await canvasPoint(-200, 140))
check(`(e) arrastar "${first}" da lista para o fluxo cria o nó`, (await nodeNames()).includes(first), await nodeNames())
await dragBetween(await centerOf(CHIP(second)), await canvasPoint(100, 330))
check(`(e) arrastar "${second}" cria o segundo nó`, (await nodeNames()).includes(second), await nodeNames())
await dragBetween(await centerOf(CHIP(third)), await canvasPoint(-200, 300))
check(`(e) arrastar "${third}" cria o terceiro nó`, (await nodeNames()).includes(third), await nodeNames())
await screenshot('e-tres-nos-1440')

// (f) líder
const leaderTexts = await evaluate(`[...document.querySelectorAll('[data-flow-canvas] text')].map((t) => t.textContent.trim()).filter((t) => t === 'Líder')`)
const leaderOnFirst = await evaluate(`(() => { const g = ${NODE(first)}; return g ? [...g.querySelectorAll('text')].some((t) => t.textContent.trim() === 'Líder') : null })()`)
check('(f) primeiro agente da cadeia marcado como líder (só ele)', leaderOnFirst === true && leaderTexts.length === 1, { leaderOnFirst, leaderTexts })

// (h) painel só com nó selecionado
check('(h) sem nó selecionado o painel de configuração não aparece', (await panelOpen()) === false)
await clickElement(`${NODE(first)}.querySelector('rect')`)
await sleep(400)
const panel = await evaluate(`(() => { const a = document.querySelector('aside'); return { textareas: a.querySelectorAll('textarea').length, text: a.innerText.replace(/\\s+/g, ' ') } })()`)
check('(h) clicar no nó abre o painel (instruções, critérios, instâncias e worktrees do líder)', panel.textareas === 2 && /Instruções/.test(panel.text) && /Critérios/.test(panel.text) && /Instâncias/.test(panel.text) && /Worktrees máximos/.test(panel.text), panel)
await screenshot('h-painel-1440')
await clickElement(buttonByLabel('Fechar'))
await sleep(300)
check('(h) Fechar fecha o painel', (await panelOpen()) === false)

// (g) seta criada e removida
const before = await solidArrows()
const firstCenter = await centerOf(`${NODE(first)}.querySelector('rect')`, false)
await mouse('mouseMoved', firstCenter.x, firstCenter.y)
await sleep(300)
const ports = await evaluate(`[...${NODE(first)}.querySelectorAll('circle.cursor-crosshair')].map((c) => { const b = c.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })`)
check('(g) 4 bolinhas de conexão por nó (com o mouse sobre o nó)', ports.length === 4, ports)
const bottomPort = ports.reduce((lowest, port) => (port.y > lowest.y ? port : lowest))
await dragBetween(bottomPort, await centerOf(`${NODE(third)}.querySelector('rect')`, false))
const after = await solidArrows()
check('(g) arrastar da bolinha até o outro nó desenha a seta', before === 0 && after === 1, { before, after })
const middle = await evaluate(`(() => { const p = ${SOLID_ARROWS}[0].previousElementSibling; const m = p.getPointAtLength(p.getTotalLength() / 2); const c = p.getScreenCTM(); return { x: m.x * c.a + c.e, y: m.y * c.d + c.f } })()`)
await mouse('mouseMoved', middle.x, middle.y)
await mouse('mousePressed', middle.x, middle.y)
await mouse('mouseReleased', middle.x, middle.y)
await sleep(300)
const REMOVE = `document.querySelector('[data-flow-canvas] g[role=button][aria-label="Remover seta"]')`
check('(g) clicar na seta a seleciona e mostra o botão de remover', await evaluate(`Boolean(${REMOVE})`))
await screenshot('g-seta-selecionada-1440')
const removeCenter = await centerOf(REMOVE, false)
const covered = await evaluate(`(() => { const hit = document.elementFromPoint(${removeCenter?.x ?? 0}, ${removeCenter?.y ?? 0}); return hit?.closest('g[role=button]')?.getAttribute('aria-label') ?? hit?.tagName })()`)
check('(g) botão "Remover seta" não fica coberto por outro nó', covered === 'Remover seta', { elementoNoPonto: covered })
await mouse('mouseMoved', removeCenter.x, removeCenter.y)
await mouse('mousePressed', removeCenter.x, removeCenter.y)
await mouse('mouseReleased', removeCenter.x, removeCenter.y)
await sleep(300)
check('(g) botão remove a seta', (await solidArrows()) === 0, await solidArrows())

// (i) cortes do canvas com os nós soltos
const clip = await evaluate(`(() => { const s = document.querySelector('[data-flow-canvas] svg[role=group]').getBoundingClientRect(); return [...document.querySelectorAll('[data-flow-canvas] g[role=button] rect')].map((r) => r.getBoundingClientRect()).filter((n) => n.width > 100).some((n) => n.right > s.right + 1 || n.left < s.left - 1) })()`)
check('(i) nenhum nó solto fica cortado pela área do fluxo', clip === false, { cortado: clip })
const desktopOverflow = await run.horizontalOverflow()
check('(i) 1440 px sem rolagem horizontal', !run.hasHorizontalScroll(desktopOverflow), desktopOverflow)

// (j) 375 px
await viewport(PHONE_WIDTH, PHONE_HEIGHT)
await sleep(SETTLE_MS)
const phone = await run.horizontalOverflow()
const scrollers = await run.verticalScrollers()
await screenshot('j-fluxo-375')
check('(j) 375 px sem rolagem horizontal', !run.hasHorizontalScroll(phone), phone)
check('(j) 375 px sem rolagem vertical (janela e contêineres de página)', scrollers.length === 0, scrollers)

cdp.close()
process.exit(run.report())
