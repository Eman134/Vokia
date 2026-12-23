// E2E da atividade do agente na conversa (AA-T2). Uso (via atividade-agente-rodar.sh): node e2e/atividade-agente.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real, CLI falso repetindo a amostra e um turno com segredos; confere a UI, o recarregar (histórico do banco) e a coluna messages.activity.
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-atividade-agente'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eaat'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const SETTLE_MS = 400
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 60000
const RELOAD_TIMEOUT_MS = 20000
const SAMPLE_REQUEST = 'repita a amostra'
const SECRETS_REQUEST = 'repita a amostra com segredos'
const PLAIN_REQUEST = 'oi'
const SAMPLE_SENTENCE = 'Leu 2 arquivos, editou 1 arquivo e executou 1 comando'
// Pensamento de 355 ms + 189 ms na amostra: abaixo do mínimo exibido, vira 1s.
const SAMPLE_THINKING = 'Pensou por 1s'
const SAMPLE_ROWS = ['Leu package.json', 'Leu teste.txt', 'Editou teste.txt +1 −1', 'Executou git status']
const SECRETS_SENTENCE = 'Executou 1 comando, editou 1 arquivo e leu 1 arquivo'
const SECRETS_ROWS_TAIL = ['Editou segredo.txt +1 −0', 'Tentou ler ausente.txt']
const SECRETS_ROW_COUNT = 3
const FORBIDDEN = ['ghp_e2eFakeToken', 'e2e-fake-bearer', 'CONTEUDO_SECRETO_E2E', 'SAIDA_COMANDO_E2E']
const EXPECTED_ACTIVITY_FLAGS = [true, true, false]
const EVIDENCE_NAME = 'atividade-final.png'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-atividade-agente.md',
  title: 'Atividade do agente na conversa (AA-T2)',
  scriptName: 'atividade-agente.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/atividade-agente-rodar.sh fake',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')

const RUNS_JS = `[...document.querySelectorAll('[data-testid="activity-run"]')]`
const RUN_SNAPSHOT_JS = `${RUNS_JS}.map((run) => ({
  thinking: run.querySelector('[data-testid="activity-thinking"]')?.textContent.trim() ?? null,
  sentence: run.querySelector('[data-testid="activity-sentence"]')?.textContent.trim() ?? null,
  rows: [...run.querySelectorAll('[data-testid="activity-row"]')].map((row) => row.textContent.replace(/\\s+/g, ' ').trim()),
}))`
const resetFake = () => writeFileSync(FAKE_CONFIG, JSON.stringify({}))
const projectId = () => evaluate(`${PROJECTS}.selected.id`)
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const runs = () => evaluate(RUN_SNAPSHOT_JS)
const bodyText = () => evaluate('document.body.innerText')
const forbiddenIn = (text) => FORBIDDEN.filter((secret) => text.includes(secret))

async function runTurn(request) {
  const args = JSON.stringify({ text: request, to: 'ember', projectId: await projectId() })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
  await sleep(SETTLE_MS * 2)
  await waitFor(`Object.values(${TEAM}.states).every((state) => state === 'idle')`, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

async function openToggles() {
  await evaluate(`${RUNS_JS}.forEach((run) => { const toggle = run.querySelector('[data-testid="activity-toggle"]'); if (toggle?.getAttribute('aria-expanded') !== 'true') toggle?.click() })`)
  await sleep(SETTLE_MS)
}

const replies = () =>
  evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'message' && entry.from === 'ember').map((entry) => ({ text: entry.text, hasActivity: Boolean(entry.activity) }))`)

async function verifyConversation(label) {
  await openToggles()
  const snapshot = await runs()
  check(`${label}: só as 2 respostas com ferramenta mostram atividade (a resposta sem ferramenta não mostra nada)`, snapshot.length === 2, snapshot)
  const [sample, secrets] = snapshot
  check(`${label}: amostra com o resumo "${SAMPLE_SENTENCE}"`, sample?.sentence === SAMPLE_SENTENCE, sample)
  check(`${label}: amostra com uma linha por ferramenta, na ordem`, sameJson(sample?.rows, SAMPLE_ROWS), sample?.rows)
  check(`${label}: amostra com "${SAMPLE_THINKING}"`, sample?.thinking === SAMPLE_THINKING, sample?.thinking)
  check(`${label}: turno de segredos com o resumo "${SECRETS_SENTENCE}"`, secrets?.sentence === SECRETS_SENTENCE, secrets)
  check(`${label}: a escrita aparece como "Editou segredo.txt +1 −0" e a falha como "Tentou ler ausente.txt"`, sameJson(secrets?.rows?.slice(1), SECRETS_ROWS_TAIL), secrets?.rows)
  check(`${label}: a linha do comando existe e não mostra segredo`, secrets?.rows?.length === SECRETS_ROW_COUNT && forbiddenIn(secrets.rows[0]).length === 0, secrets?.rows?.[0])
  check(`${label}: turno de segredos sem "Pensou por" (não houve pensamento)`, secrets?.thinking === null, secrets?.thinking)
  const body = await bodyText()
  check(`${label}: nenhum segredo nem saída de comando no texto da conversa`, forbiddenIn(body).length === 0, forbiddenIn(body))
  const titles = await evaluate(`${RUNS_JS}.flatMap((run) => [...run.querySelectorAll('[data-testid="activity-row"]')].map((row) => row.title))`)
  check(`${label}: o title das linhas (alvo completo) também não vaza segredo`, forbiddenIn(titles.join('\n')).length === 0, titles)
}

async function reloadToConversations() {
  await evaluate('location.reload()')
  await sleep(SETTLE_MS * 4)
  await waitForAppMount()
  await waitFor(`${PROJECTS}.projects.some((project) => project.selected)`, RELOAD_TIMEOUT_MS)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await waitFor(`${RUNS_JS}.length > 0`, RELOAD_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

async function run() {
  resetFake()
  await selectBaseProject(evaluate)
  await runTurn(SAMPLE_REQUEST)
  await runTurn(SECRETS_REQUEST)
  await runTurn(PLAIN_REQUEST)

  const live = await replies()
  check('três respostas de Ember no feed; só as duas com ferramenta carregam atividade', sameJson(live.map((reply) => reply.hasActivity), EXPECTED_ACTIVITY_FLAGS), live)
  await verifyConversation('ao vivo')

  await reloadToConversations()
  const reloaded = await replies()
  check('recarregar: o histórico vem do banco com a atividade nas mesmas duas respostas', sameJson(reloaded.map((reply) => reply.hasActivity), EXPECTED_ACTIVITY_FLAGS), reloaded)
  await verifyConversation('recarregado')

  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, EVIDENCE_NAME), Buffer.from(data, 'base64'))
}

function verifyDatabase() {
  const rows = kit.readDb(`SELECT id, from_agent, activity FROM messages WHERE from_agent = 'ember' ORDER BY id`)
  check('banco: três respostas de Ember, só as duas com ferramenta têm messages.activity', sameJson(rows.map((row) => row.activity !== null), EXPECTED_ACTIVITY_FLAGS), rows.map((row) => row.activity !== null))
  const stored = rows.map((row) => row.activity ?? '').join('\n')
  check('banco: messages.activity não contém token, bearer, conteúdo do Write nem saída de comando', forbiddenIn(stored).length === 0, forbiddenIn(stored))
  const everything = kit.readDb('SELECT * FROM messages').map((row) => JSON.stringify(row)).join('\n')
  check('banco: nenhuma coluna de messages guarda segredo ou saída de comando', forbiddenIn(everything).length === 0, forbiddenIn(everything))
  const parsed = rows.filter((row) => row.activity !== null).map((row) => JSON.parse(row.activity))
  check('banco: a atividade guardada tem 4 ferramentas na amostra e 3 no turno de segredos', sameJson(parsed.map((activity) => activity.tools.length), [4, SECRETS_ROW_COUNT]), parsed.map((activity) => activity.tools.length))
  check('banco: a falha do Read ficou com status "failed"', parsed[1]?.tools?.[2]?.status === 'failed', parsed[1]?.tools)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
  if (MODE === 'pre') return resetDataDir()
  if (MODE === 'post') return verifyDatabase()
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
