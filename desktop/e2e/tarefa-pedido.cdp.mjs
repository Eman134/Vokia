// "Iniciou tarefa" e "Virar pedido" na conversa. Uso (via tarefa-pedido-rodar.sh): node e2e/tarefa-pedido.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real, CLI falso chamando o servidor MCP real do app (ferramenta <nome> <json>) e repetindo a captura real do stream.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-tarefa-pedido'
const SHOTS_DIR = resolve('e2e/evidencias-visual')
const SHOT_SUFFIX = '-v4'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2etarefa'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const SETTLE_MS = 450
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 90000
const AGENT = 'ember'
const CARD_TITLE = 'Tarefa do teste'
const PROPOSAL_TITLE = 'Pedido indicado pelo agente'
const PROPOSAL_LABEL = 'Virar pedido'
const UNKNOWN_CARD = 'item-999'
const STARTED_ROW = `Iniciou tarefa ${CARD_TITLE}`
const DONE_ROW = 'Concluiu tarefa Tarefa concluída de exemplo · 2/2'
const NEWLINE = String.fromCharCode(10)

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: join(OUT_DIR, 'RESULTADO-tarefa-pedido.md'),
  title: 'Iniciou tarefa e Virar pedido (v4)',
  scriptName: 'tarefa-pedido.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/tarefa-pedido-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')

const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const resetFake = () => writeFileSync(FAKE_CONFIG, JSON.stringify({}))
const projectId = () => evaluate(`${PROJECTS}.selected.id`)
const backlog = async () => (await invoke('list_backlog', { projectId: await projectId() })).ok.items

async function shot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  const path = join(SHOTS_DIR, name.replace('.png', `${SHOT_SUFFIX}.png`))
  writeFileSync(path, Buffer.from(data, 'base64'))
  check(`captura salva: ${path}`, true, path)
}

async function runTurn(request) {
  const args = JSON.stringify({ text: request, to: AGENT, projectId: await projectId() })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
  await sleep(SETTLE_MS)
  await waitFor(`Object.values(${TEAM}.states).every((state) => state === 'idle')`, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS * 2)
}

async function lastRows() {
  await evaluate(`(() => { const run = [...document.querySelectorAll('[data-testid="activity-run"]')].at(-1); const toggle = run?.querySelector('[data-testid="activity-toggle"]'); if (toggle && toggle.getAttribute('aria-expanded') !== 'true') toggle.click() })()`)
  await sleep(SETTLE_MS)
  const raw = await evaluate(`(() => { const run = [...document.querySelectorAll('[data-testid="activity-run"]')].at(-1); return run ? [...run.querySelectorAll('[data-testid="activity-row"]')].map((row) => row.innerText) : null })()`)
  return raw === null ? null : raw.map((text) => text.split(NEWLINE).join(' ').split(String.fromCharCode(9)).join(' ').trim())
}

async function scrollToEnd() {
  await evaluate(`[...document.querySelectorAll('section *')].filter((el) => el.scrollHeight > el.clientHeight + 10 && getComputedStyle(el).overflowY === 'auto').forEach((el) => { el.scrollTop = el.scrollHeight })`)
  await sleep(SETTLE_MS)
}

const proposalButtons = () => evaluate(`[...document.querySelectorAll('section button')].filter((button) => button.innerText.trim() === ${JSON.stringify(PROPOSAL_LABEL)}).map((button) => ({ disabled: button.disabled }))`)
const messageCount = () => evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'message' && entry.from === '${AGENT}').length`)

async function createCard(title) {
  await runTurn(`ferramenta create_card ${JSON.stringify({ title })}`)
  const card = (await backlog()).find((item) => item.title === title)
  check(`preparo: o agente criou o card "${title}" no backlog (origem agente)`, card?.origin === 'agente', card)
  return card
}

async function moveAndRead(card) {
  await runTurn(`ferramenta move_card ${JSON.stringify({ id: card.id, column: 'In progress' })}`)
  const moved = (await backlog()).find((item) => item.id === card.id)
  check(`(1) ${card.id} movido para In progress no banco real`, moved?.column === 'In progress', moved?.column)
  return lastRows()
}

async function startedScenario() {
  const first = await createCard('Tarefa sem backlog carregado')
  const second = await createCard(CARD_TITLE)
  const beforeLoad = await moveAndRead(first)
  check('(1) observação: com o Backlog ainda não aberto na sessão, o card não é identificado e não há linha "Iniciou tarefa"', Array.isArray(beforeLoad) ? beforeLoad.every((row) => !row.startsWith('Iniciou tarefa')) : true, beforeLoad)
  await scrollToEnd()
  await shot('atividade-sem-backlog-carregado.png')
  await evaluate(`${NAVIGATION}.goTo('backlog')`)
  await sleep(SETTLE_MS * 4)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS * 2)
  const rows = await moveAndRead(second)
  check(`(1) com o card conhecido pelo app, a atividade mostra "${STARTED_ROW}" (título do card, não o id)`, Array.isArray(rows) && rows.some((row) => row === STARTED_ROW), rows)
  await scrollToEnd()
  await shot('atividade-iniciou-tarefa.png')

  await runTurn(`ferramenta move_card ${JSON.stringify({ id: UNKNOWN_CARD, column: 'In progress' })}`)
  const unknownRows = await lastRows()
  check('(1) card não identificado (item-999 não existe): nenhuma linha "Iniciou tarefa" e nenhum id cru na linha', Array.isArray(unknownRows) ? unknownRows.every((row) => !row.startsWith('Iniciou tarefa')) && unknownRows.every((row) => !row.includes(UNKNOWN_CARD)) : true, unknownRows)
  await scrollToEnd()
  await shot('atividade-card-nao-identificado.png')

  await runTurn('repita a captura')
  const done = await lastRows()
  check(`(1) depois da conclusão aparece "${DONE_ROW}" (k/N pelos ids reais)`, Array.isArray(done) && done.includes(DONE_ROW), done)
  await scrollToEnd()
  await shot('atividade-concluiu-tarefa.png')
}

async function proposalScenario() {
  await runTurn('oi')
  await scrollToEnd()
  const before = await proposalButtons()
  check(`(2) mensagens sem proposta não mostram "${PROPOSAL_LABEL}" (respostas até aqui: ${await messageCount()})`, before.length === 0, before)
  await runTurn(`ferramenta propose_request ${JSON.stringify({ title: PROPOSAL_TITLE, detail: 'Detalhe do pedido proposto.' })}`)
  await scrollToEnd()
  const shown = await proposalButtons()
  check(`(2) a resposta com proposta mostra exatamente um "${PROPOSAL_LABEL}", habilitado`, shown.length === 1 && shown[0].disabled === false, shown)
  await shot('pedido-botao-virar-pedido.png')

  const cardsBefore = (await backlog()).filter((item) => item.title === PROPOSAL_TITLE).length
  await clickElement(`[...document.querySelectorAll('section button')].find((button) => button.innerText.trim() === ${JSON.stringify(PROPOSAL_LABEL)})`)
  await sleep(SETTLE_MS * 3)
  const created = (await backlog()).filter((item) => item.title === PROPOSAL_TITLE)
  check('(2) clicar em "Virar pedido" cria um card no backlog com origem "agente"', cardsBefore === 0 && created.length === 1 && created[0].origin === 'agente', { cardsBefore, created: created.map((item) => ({ id: item.id, origin: item.origin, column: item.column })) })
  const afterFirst = await proposalButtons()
  await scrollToEnd()
  await shot('pedido-criado.png')

  await evaluate(`[...document.querySelectorAll('section button')].find((button) => button.innerText.trim() === ${JSON.stringify(PROPOSAL_LABEL)})?.click()`)
  await sleep(SETTLE_MS * 3)
  const again = (await backlog()).filter((item) => item.title === PROPOSAL_TITLE)
  check('(2) o segundo clique é recusado: botão desabilitado e continua um só card', afterFirst.length === 1 && afterFirst[0].disabled === true && again.length === 1, { afterFirst, cards: again.length })

  await evaluate(`${NAVIGATION}.goTo('backlog')`)
  await sleep(SETTLE_MS * 3)
  await shot('pedido-no-backlog.png')
}

async function run() {
  mkdirSync(SHOTS_DIR, { recursive: true })
  resetFake()
  await selectBaseProject(evaluate)
  const dismiss = `[...document.querySelectorAll('[data-testid="profile-dialog"] button')].find((button) => button.textContent.trim() === 'Agora não')`
  if (await evaluate(`Boolean(${dismiss})`)) await clickElement(dismiss)
  await sleep(SETTLE_MS)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
  await startedScenario()
  await proposalScenario()
  check('roteiro executou até o fim (sem queda do app no meio)', true, '')
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') return resetDataDir()
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
