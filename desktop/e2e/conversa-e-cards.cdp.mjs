// E2E do divisor de datas, da linha de thread e do uso e do Triar nos cards. Uso (via conversa-e-cards-rodar.sh): node e2e/conversa-e-cards.cdp.mjs
// App Tauri real e banco novo; as mensagens de outros dias são injetadas, porque o banco grava a hora atual.
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const AGENT = 'ember'
const MEMBERS = [AGENT, 'lumen']
const DB_PATH = join(process.env.APPDATA, 'com.vokia.desktop.e2econversacards', 'vokia.db')
const MINUTE_MS = 60_000
const NOW = new Date()
const midday = (daysAgo) => new Date(NOW.getFullYear(), NOW.getMonth(), NOW.getDate() - daysAgo, 12).getTime()
const OLD = new Date(NOW.getFullYear() - 1, 2, 5, 12).getTime()
const DAYS = [OLD, OLD + 60_000, midday(1), midday(1) + 60_000, NOW.getTime()]
const LABELS = [`5 de março de ${NOW.getFullYear() - 1}`, 'Ontem', 'Hoje']

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-conversa-e-cards.md',
  title: 'Divisor de datas, linha de thread e cards',
  scriptName: 'conversa-e-cards.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/conversa-e-cards-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const labels = () => evaluate(`[...document.querySelectorAll('[data-testid=day-divider]')].map((el) => el.innerText.trim())`)
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const theme = (name) => evaluate(`document.documentElement.dataset.theme = '${name}'`)

// Ordem na tela: cada divisor logo acima da primeira mensagem do dia dele.
const order = () => evaluate(`(() => {
  const found = [...document.querySelectorAll('[data-testid=day-divider]')].map((el) => ({ y: el.getBoundingClientRect().top, what: el.innerText.trim() }))
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = /^dia-\\d$/.exec(node.nodeValue.trim())?.[0]
    if (text) found.push({ y: node.parentElement.getBoundingClientRect().top, what: text })
  }
  return found.sort((a, b) => a.y - b.y).map((item) => item.what)
})()`)
const EXPECTED_ORDER = [LABELS[0], 'dia-0', 'dia-1', LABELS[1], 'dia-2', 'dia-3', LABELS[2], 'dia-4']

async function checkRoom(projectId) {
  const room = await must('create_ephemeral_room', {
    draft: { kind: 'chat', title: 'Thread com dias', projectId, members: [], instructions: '', isTemporary: true, providerId: 'claude', model: 'opus' },
  })
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  await evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(room.id)})`)
  await sleep(800)
  check('thread vazia não mostra divisor', same(await labels(), []))
  for (const [index, createdAt] of DAYS.entries()) {
    await must('plugin:event|emit', {
      event: 'ephemeral:assistant-message',
      payload: { roomId: room.id, assistantMessage: { id: 9001 + index, roomId: room.id, fromAgent: 'claude', toAgent: 'user', text: `dia-${index}`, activity: null, usage: null, createdAt } },
    })
  }
  const shown = await waitUntil(async () => same(await labels(), LABELS), TIMEOUT_MS)
  check('a thread separa data, ontem e hoje', shown, await labels())
  check('cada divisor fica acima da primeira mensagem do dia', same(await order(), EXPECTED_ORDER), await order())
  await screenshot('01-thread')
}

async function checkChannels(projectId) {
  const channel = await must('create_channel', { projectId, name: 'front', members: MEMBERS })
  const other = await must('create_channel', { projectId, name: 'back', members: MEMBERS })
  await evaluate(`${STORE('channels')}.load?.()`)
  const open = async (id) => {
    await evaluate(`${STORE('navigation')}.openConversation()`)
    await evaluate(`${STORE('feed')}.showScreen({ kind: 'channel', channel: ${id} })`)
    await sleep(800)
  }
  await open(channel.id)
  for (const [index, time] of DAYS.entries()) {
    await evaluate(`${STORE('feed')}.feed.push(${JSON.stringify({ type: 'message', from: AGENT, to: 'user', text: `dia-${index}`, time, projectId, channelId: channel.id })})`)
  }
  const shown = await waitUntil(async () => same(await labels(), LABELS), TIMEOUT_MS)
  check('o canal separa data, ontem e hoje', shown, await labels())
  check('no canal cada divisor fica acima da primeira mensagem do dia', same(await order(), EXPECTED_ORDER), await order())
  await theme('light')
  await sleep(300)
  await screenshot('02-canal-claro')
  await theme('dark')
  await open(other.id)
  check('os divisores não aparecem em outro canal', same(await labels(), []), await labels())
}

// O ícone do projeto sai da frente do nome e fica entre o estado e o horário.
async function checkSidebar() {
  const found = await waitUntil(() => evaluate(`(() => {
    const row = document.querySelector('[data-testid=sidebar-recent] [data-testid=sidebar-thread]')
    if (!row) return false
    const title = row.firstElementChild.firstElementChild
    const icon = row.firstElementChild.lastElementChild.querySelector('svg.size-3\\\\.5, .size-3\\\\.5')
    return { first: title.tagName, title: title.innerText.trim(), icon: Boolean(icon), after: icon ? icon.getBoundingClientRect().left >= title.getBoundingClientRect().right : false }
  })()`), TIMEOUT_MS)
  check('nas recentes o ícone do projeto fica à direita do nome', found && found.first === 'SPAN' && found.icon && found.after, found)
}

// Mensagem medida gravada como o orquestrador grava, sem anunciar: é o estado de quem reabre o app.
function storeMessage(projectId, itemId, minutesAgo, usage) {
  const db = new DatabaseSync(DB_PATH)
  try {
    db.exec('PRAGMA busy_timeout = 5000')
    db.prepare('INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, item_id, usage) VALUES (?, ?, ?, ?, ?, ?, ?)').run(
      projectId, AGENT, 'user', 'feito', Date.now() - minutesAgo * MINUTE_MS, itemId, JSON.stringify(usage),
    )
  } finally {
    db.close()
  }
}

async function createCard(projectId, title, column) {
  const card = await must('create_backlog_item', { projectId, request: { title, description: '', origin: 'usuario' }, workspace: null })
  if (column !== 'Backlog') await must('move_backlog_item', { projectId, id: card.id, column })
  return card.id
}

async function reopenApp() {
  await evaluate(`location.reload()`)
  await sleep(1500)
  await cdp.waitForAppMount()
  await waitUntil(() => evaluate(`Boolean(${STORE('projects')}?.selected)`), TIMEOUT_MS)
  await dismissCornerOverlays(evaluate)
}

async function checkCardUsage(projectId) {
  const cards = { progress: await createCard(projectId, 'Card em andamento com nome comprido', 'In progress') }
  for (const [key, column] of [['backlog', 'Backlog'], ['ready', 'Ready'], ['review', 'In review']]) cards[key] = await createCard(projectId, `Card ${column}`, column)
  storeMessage(projectId, cards.progress, 125, { costUsd: 0.5, durationMs: 60_000 })
  storeMessage(projectId, cards.progress, 124, { costUsd: 0.25, durationMs: 5_000 })
  storeMessage(projectId, cards.review, 45, { costUsd: 1, durationMs: 9_000 })
  await reopenApp()
  await evaluate(`${STORE('navigation')}.goTo('backlog')`)
  const usage = () => evaluate(`[...document.querySelectorAll('[data-testid=card-usage]')].map((el) => el.innerText.trim()).sort()`)
  const expected = ['$0.75 · 1m 5s', '$1.00 · 9s']
  check('o card mostra custo e tempo sem a thread ter sido aberta', await waitUntil(async () => same(await usage(), expected), TIMEOUT_MS), await usage())
  await screenshot('03-quadro')
  await evaluate(`${STORE('feed')}.ensureThreadHistory(${JSON.stringify(cards.progress)})`)
  await sleep(800)
  check('carregar o histórico da thread não soma o uso duas vezes', same(await usage(), expected), await usage())
  await checkTriage(cards)
}

async function checkTriage(cards) {
  const seen = {}
  for (const [key, id] of Object.entries(cards)) {
    await evaluate(`${STORE('backlog')}.open(${JSON.stringify(id)})`)
    await waitUntil(() => evaluate(`Boolean(document.querySelector('[role=dialog]'))`), TIMEOUT_MS)
    await sleep(400)
    seen[key] = await evaluate(`[...document.querySelectorAll('[role=dialog] button')].some((el) => el.innerText.trim() === 'Triar')`)
    if (key === 'progress') await screenshot('04-card-em-andamento')
    await evaluate(`${STORE('backlog')}.close()`)
    await sleep(200)
  }
  check('Triar só aparece em A fazer e Pronto', same(seen, { progress: false, backlog: true, ready: true, review: false }), seen)
}

const sideRows = () => evaluate(`[...document.querySelectorAll('[data-testid=sidebar-recent] [data-testid=sidebar-thread]')].map((row) => {
  const time = row.lastElementChild
  const icon = row.firstElementChild.lastElementChild.lastElementChild.getBoundingClientRect()
  const text = document.createRange()
  text.selectNodeContents(time)
  const gap = text.getBoundingClientRect().left - icon.right
  const dots = row.parentElement.querySelector('[data-testid=work-hub-thread-actions-trigger]')
  const box = row.getBoundingClientRect()
  return { title: row.innerText, gap: Math.round(gap), time: time.innerText.trim(), overflow: time.scrollWidth > time.clientWidth, icon: Math.round(icon.left), timeOpacity: Number(getComputedStyle(time).opacity), dotsOpacity: Number(getComputedStyle(dots).opacity), x: box.left + 30, y: box.top + box.height / 2 }
})`)

// Com o mouse fora, a linha aberta mantém o horário; sobre ela, os três pontos ocupam o lugar.
async function checkThreadRow() {
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await waitUntil(async () => (await sideRows()).length >= 3, TIMEOUT_MS)
  const rows = await sideRows()
  check('os ícones das recentes ficam na mesma coluna', rows.length >= 3 && new Set(rows.map((row) => row.icon)).size === 1, rows)
  check('a coluna do horário não sobra: encosta no maior texto', Math.min(...rows.map((row) => row.gap)) <= 8, rows.map((row) => [row.time, row.gap]))
  check('o horário cabe na coluna', rows.every((row) => row.time !== '' && !row.overflow), rows)
  const { x, y } = rows[0]
  const mouse = (type, px, py, extra = {}) => cdp.send('Input.dispatchMouseEvent', { type, x: px, y: py, ...extra })
  await mouse('mouseMoved', x, y)
  await mouse('mousePressed', x, y, { button: 'left', clickCount: 1 })
  await mouse('mouseReleased', x, y, { button: 'left', clickCount: 1 })
  await sleep(700)
  const hovered = (await sideRows()).find((row) => row.y === y)
  check('com o mouse em cima aparecem os três pontos no lugar do horário', hovered.dotsOpacity === 1 && hovered.timeOpacity === 0, hovered)
  await mouse('mouseMoved', 800, 400)
  await sleep(500)
  const selected = (await sideRows()).find((row) => row.y === y)
  check('a thread selecionada mantém o horário com o mouse fora', selected.dotsOpacity === 0 && selected.timeOpacity === 1, selected)
  await screenshot('05-barra-lateral')
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  const project = await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  await theme('dark')
  await checkRoom(project.id)
  await checkSidebar()
  await checkChannels(project.id)
  await checkCardUsage(project.id)
  await checkThreadRow()
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
}
process.exit(exitCode)
