// "Iniciou tarefa" sem visitar a página Backlog, em dois projetos. Uso (via iniciou-v5-rodar.sh): node e2e/iniciou-v5.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real, CLI falso chamando o servidor MCP real do app (ferramenta <nome> <json>).
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-iniciou-v5'
const SHOTS_DIR = resolve('e2e/evidencias-visual')
const SHOT_SUFFIX = '-final'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2einiciouv5'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const SETTLE_MS = 450
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 90000
const AGENT = 'ember'
const FIRST_TITLE = 'Tarefa do projeto um'
const SECOND_TITLE = 'Tarefa do projeto dois'
const SECOND_PROJECT = 'Segundo projeto E2E'
const SECOND_FOLDER = join(tmpdir(), 'vokia-e2e-iniciou-segundo')
const NEWLINE = String.fromCharCode(10)

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: join(OUT_DIR, 'RESULTADO-iniciou-v5.md'),
  title: 'Iniciou tarefa sem abrir o Backlog (v5)',
  scriptName: 'iniciou-v5.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/iniciou-v5-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')

const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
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
  return raw === null ? null : raw.map((text) => text.split(NEWLINE).join(' ').trim())
}

async function scrollToEnd() {
  await evaluate(`[...document.querySelectorAll('section *')].filter((el) => el.scrollHeight > el.clientHeight + 10 && getComputedStyle(el).overflowY === 'auto').forEach((el) => { el.scrollTop = el.scrollHeight })`)
  await sleep(SETTLE_MS)
}

async function startedIn(title, label, shotName) {
  await runTurn(`ferramenta create_card ${JSON.stringify({ title })}`)
  const card = (await backlog()).find((item) => item.title === title)
  check(`${label}: o agente criou o card "${title}" (origem agente)`, card?.origin === 'agente', card)
  await runTurn(`ferramenta move_card ${JSON.stringify({ id: card.id, column: 'In progress' })}`)
  const moved = (await backlog()).find((item) => item.id === card.id)
  const rows = await lastRows()
  check(`${label}: ${card.id} foi movido para In progress no banco real`, moved?.column === 'In progress', moved?.column)
  check(`${label}: a atividade mostra "Iniciou tarefa ${title}" (título do card)`, Array.isArray(rows) && rows.includes(`Iniciou tarefa ${title}`), rows)
  const reply = `Card ${card.id} movido para In progress.`
  const inFeed = await evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'message' && entry.text.includes(${JSON.stringify(reply)})).length`)
  const inScreen = await evaluate(`(document.querySelector('section')?.innerText ?? '').split(${JSON.stringify(`Resultado de move_card: ${reply}`)}).length - 1`)
  check(`${label}: a resposta do move_card ("${reply}") aparece uma só vez (feed: ${inFeed}, tela: ${inScreen})`, inFeed === 1 && inScreen === 1, { inFeed, inScreen })
  await scrollToEnd()
  await shot(shotName)
}

async function run() {
  mkdirSync(SHOTS_DIR, { recursive: true })
  writeFileSync(FAKE_CONFIG, JSON.stringify({}))
  await selectBaseProject(evaluate)
  const dismiss = `[...document.querySelectorAll('[data-testid="profile-dialog"] button')].find((button) => button.textContent.trim() === 'Agora não')`
  if (await evaluate(`Boolean(${dismiss})`)) await clickElement(dismiss)
  await sleep(SETTLE_MS)
  await evaluate(`window.__pages = []; ${NAVIGATION}.$subscribe((_, state) => window.__pages.push(state.page)); window.__pages.push(${NAVIGATION}.page)`)

  await startedIn(FIRST_TITLE, 'projeto 1', 'atividade-iniciou-projeto-1.png')

  mkdirSync(SECOND_FOLDER, { recursive: true })
  const created = await invoke('create_project', { input: { name: SECOND_PROJECT, symbol: 'folder', description: '', origin: { kind: 'folder', path: SECOND_FOLDER } } })
  const selected = await invoke('select_project', { id: created.ok.id })
  await evaluate(`${PROJECTS}.load()`)
  await waitFor(`${PROJECTS}.selected?.name === ${JSON.stringify(SECOND_PROJECT)}`)
  check('troca de projeto: o projeto selecionado é o segundo', created.err === undefined && selected.err === undefined && (await evaluate(`${PROJECTS}.selected.name`)) === SECOND_PROJECT, { created, selected })
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS * 2)
  await startedIn(SECOND_TITLE, 'projeto 2', 'atividade-iniciou-projeto-2.png')

  const pages = await evaluate('window.__pages')
  check('o Backlog não foi aberto em nenhum momento da sessão', !pages.includes('backlog'), pages)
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
