// AT-5: atividade e "pensando" na conversa. Uso (via atividade-rodar.sh): node e2e/atividade.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real e CLI falso reproduzindo a captura real do stream (e2e/fake/atividade-aat0.jsonl). Sem mock do front.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-atividade'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eatividade'
const RESULT_PATH = process.env.E2E_RESULT || 'e2e/RESULTADO-atividade.md'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const SETTLE_MS = 400
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 90000
const RELOAD_TIMEOUT_MS = 20000
const SAMPLE_MS = 40
const CAPTURE_REQUEST = 'repita a captura'
const WORK_SECONDS = 6
const WORK_REQUEST = `trabalhe ${WORK_SECONDS}s`
const AGENT = 'ember'
const AGENT_NAME = 'Ember'
const MIN_CLOCK_VALUES = 3
const MAX_FIRST_CLOCK_SECONDS = 2
const EVIDENCE_NAME = 'atividade-final.png'
const CHEVRONS = /[▸▾]/g

// Linhas esperadas pelos dados reais da captura (Read offset 2 limit 2; Read sem limite; Glob; Grep; 2 TaskCreate; TaskUpdate completed da tarefa 2).
const CAPTURE_ROWS = [
  'Leu a.txt (L2-3)',
  'Leu b.md',
  'Encontrou **/*.md · 1 arquivo',
  'Buscou linha',
  'Tarefas criadas · 2 tarefas',
  'Concluiu tarefa Tarefa concluída de exemplo · 2/2',
]
const CAPTURE_TASK_NAMES = ['Tarefa pendente de exemplo', 'Tarefa concluída de exemplo']
const CAPTURE_SENTENCE = 'Leu 2 arquivos, buscou 2 vezes e usou 3 ferramentas'
// Depois do relógio o bloco pode trazer o texto que o agente já escreveu no turno.
const CLOCK_RE = /^Pensando… (\d+):(\d{2})(?: |$)/
const FINAL_THINKING_RE = /^Pensou por \d+:\d{2}$/

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: RESULT_PATH,
  title: 'Atividade e pensando na conversa (AT-5)',
  scriptName: 'atividade.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/atividade-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')

const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const resetFake = () => writeFileSync(FAKE_CONFIG, JSON.stringify({}))
const projectId = () => evaluate(`${PROJECTS}.selected.id`)

const DISMISS_PROFILE_JS = `[...document.querySelectorAll('[data-testid="profile-dialog"] button')].find((button) => button.textContent.trim() === 'Agora não')`
const RUNS_JS = `[...document.querySelectorAll('[data-testid="activity-run"]')]`
const ROW_TEXT_JS = `(row) => row.innerText.replace(/\\s+/g, ' ').replace(/[▸▾]/g, '').trim()`

// Amostrador na página: guarda, a cada SAMPLE_MS, o estado do agente, o bloco "pendente" e as linhas ao vivo.
const INSTALL_SAMPLER_JS = `(() => {
  window.__samples = []
  const rowText = ${ROW_TEXT_JS}
  window.__sampler = setInterval(() => {
    const status = document.querySelector('[role="status"][aria-label]')
    window.__samples.push({
      at: Date.now(),
      state: ${TEAM}.states['${AGENT}'] ?? 'idle',
      status: status ? status.innerText.replace(/\\s+/g, ' ').trim() : null,
      statusLabel: status?.getAttribute('aria-label') ?? null,
      portrait: Boolean(status?.querySelector('svg[role="img"][aria-label="Avatar de ${AGENT_NAME}"]')),
      live: [...document.querySelectorAll('[data-testid="activity-live"] [data-testid="activity-row"]')].map((row) => rowText(row)),
    })
  }, ${SAMPLE_MS})
})()`
const STOP_SAMPLER_JS = `(() => { clearInterval(window.__sampler); return window.__samples })()`

async function dismissProfileDialog() {
  if (await evaluate(`Boolean(${DISMISS_PROFILE_JS})`)) await clickElement(DISMISS_PROFILE_JS)
  await sleep(SETTLE_MS)
}

async function runTurn(request) {
  await evaluate(INSTALL_SAMPLER_JS)
  const args = JSON.stringify({ text: request, to: AGENT, projectId: await projectId() })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
  await sleep(SETTLE_MS * 2)
  await waitFor(`Object.values(${TEAM}.states).every((state) => state === 'idle')`, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  const samples = await evaluate(STOP_SAMPLER_JS)
  writeFileSync(join(OUT_DIR, `amostras-${request.replaceAll(' ', '-')}.json`), JSON.stringify(samples))
  return samples
}

const runs = () =>
  evaluate(`(() => {
    const rowText = ${ROW_TEXT_JS}
    return ${RUNS_JS}.map((run) => ({
      thinking: run.querySelector('[data-testid="activity-thinking"]')?.textContent.trim() ?? null,
      sentence: run.querySelector('[data-testid="activity-sentence"]')?.textContent.trim() ?? null,
      expanded: run.querySelector('[data-testid="activity-toggle"]')?.getAttribute('aria-expanded') ?? null,
      rows: [...run.querySelectorAll('[data-testid="activity-row"]')].map((row) => rowText(row)),
    }))
  })()`)

async function openToggle(index) {
  await evaluate(`(() => { const toggle = ${RUNS_JS}[${index}]?.querySelector('[data-testid="activity-toggle"]'); if (toggle?.getAttribute('aria-expanded') !== 'true') toggle?.click() })()`)
  await sleep(SETTLE_MS)
}

async function reloadToConversations() {
  await evaluate('location.reload()')
  await sleep(SETTLE_MS * 4)
  await waitForAppMount()
  await waitFor(`${PROJECTS}.projects.some((project) => project.selected)`, RELOAD_TIMEOUT_MS)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await waitFor(`${RUNS_JS}.length > 0`, RELOAD_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  await dismissProfileDialog()
}

function checkPending(samples, tag) {
  const pending = samples.filter((sample) => sample.status !== null && sample.status !== '')
  const sending = pending.filter((sample) => sample.state === 'sending')
  const thinking = pending.filter((sample) => sample.state === 'thinking')
  const startsWithName = (sample) => sample.status.startsWith(`${AGENT_NAME} ·`)
  check(`${tag}: em "Enviando" a linha mostra a foto de ${AGENT_NAME} e o texto "Enviando…", sem relógio`, sending.length > 0 && sending.every((sample) => sample.portrait && startsWithName(sample) && sample.status === `${AGENT_NAME} · Enviando…`), { sending: sending.length, first: sending[0] })
  check(`${tag}: em "Pensando" a linha mostra a foto de ${AGENT_NAME}, e o texto começa pelo nome, não por uma inicial em círculo`, thinking.length > 0 && thinking.every((sample) => sample.portrait && startsWithName(sample)), { thinking: thinking.length, first: thinking[0] })
  check(`${tag}: o rótulo de acessibilidade acompanha o estado ("${AGENT_NAME} está enviando" / "está pensando")`, sending.every((sample) => sample.statusLabel === `${AGENT_NAME} está enviando`) && thinking.every((sample) => sample.statusLabel === `${AGENT_NAME} está pensando`), { sending: sending[0]?.statusLabel, thinking: thinking[0]?.statusLabel })
  const idle = samples.filter((sample) => sample.state === 'idle' && sample.at > (thinking.at(-1)?.at ?? Infinity))
  check(`${tag}: ao terminar o turno a linha some (nenhuma foto sobra com o agente livre)`, idle.length > 0 && idle.every((sample) => !sample.portrait && (sample.status ?? '') === ''), idle.slice(0, 2))
  return thinking
}

function checkClock(thinking, tag) {
  const clocks = thinking.map((sample) => CLOCK_RE.exec(sample.status.replace(`${AGENT_NAME} · `, ''))).filter(Boolean)
  const seconds = clocks.map((match) => Number(match[1]) * 60 + Number(match[2]))
  const distinct = [...new Set(seconds)]
  check(`${tag}: o relógio aparece em m:ss ("Pensando… 0:03") em todas as amostras com o agente pensando`, clocks.length > 0 && clocks.length === thinking.length, { clocks: clocks.length, thinking: thinking.length, first: thinking[0]?.status })
  check(`${tag}: o relógio nunca volta e passa por ao menos ${MIN_CLOCK_VALUES} valores diferentes em ${WORK_SECONDS}s`, seconds.every((value, index) => index === 0 || value >= seconds[index - 1]) && distinct.length >= MIN_CLOCK_VALUES, distinct)
  check(`${tag}: o relógio começa perto de 0:00 (conta do instante em que o estado virou pensando)`, seconds.length > 0 && seconds[0] <= MAX_FIRST_CLOCK_SECONDS, seconds.slice(0, 3))
  check(`${tag}: o último valor do relógio cabe no turno (≤ ${WORK_SECONDS + 2}s)`, seconds.length > 0 && Math.max(...seconds) <= WORK_SECONDS + 2 && Math.max(...seconds) >= WORK_SECONDS - 3, Math.max(...seconds))
}

async function checkCaptureLive(samples) {
  const lives = samples.map((sample) => sample.live).filter((rows) => rows.length > 0)
  const distinctSizes = [...new Set(lives.map((rows) => rows.length))]
  const last = lives.at(-1) ?? []
  check('ao vivo: as linhas aparecem enquanto o agente ainda pensa, crescendo na ordem do stream', lives.length > 1 && distinctSizes.length > 2 && lives.every((rows, index) => index === 0 || rows.length >= lives[index - 1].length), { distinctSizes })
  check('ao vivo: o último retrato traz as linhas reais da captura (Leu a.txt (L2-3), Encontrou…, Tarefas criadas…)', sameJson(last, CAPTURE_ROWS), last)
}

async function verifyCaptureRows(label) {
  await openToggle(0)
  const [run] = await runs()
  check(`${label}: recolhido por padrão e resumo "${CAPTURE_SENTENCE}"`, run?.sentence === CAPTURE_SENTENCE, run)
  check(`${label}: Read com offset 2 e limit 2 mostra o intervalo (L2-3); sem limit não mostra intervalo`, run?.rows?.[0] === CAPTURE_ROWS[0] && run?.rows?.[1] === CAPTURE_ROWS[1], run?.rows?.slice(0, 2))
  check(`${label}: Glob aparece como "Encontrou **/*.md · 1 arquivo"`, run?.rows?.[2] === CAPTURE_ROWS[2], run?.rows?.[2])
  check(`${label}: duas tarefas criadas viram uma linha "Tarefas criadas · 2 tarefas"`, run?.rows?.[4] === CAPTURE_ROWS[4], run?.rows?.[4])
  check(`${label}: a tarefa 2 concluída aparece como "Concluiu tarefa … · 2/2" (posição k de N pelos ids reais)`, run?.rows?.[5] === CAPTURE_ROWS[5], run?.rows?.[5])
  check(`${label}: o conjunto completo de linhas é exatamente o da captura, na ordem`, sameJson(run?.rows, CAPTURE_ROWS), run?.rows)
  await evaluate(`${RUNS_JS}[0].querySelectorAll('[data-testid="activity-row"] button[aria-expanded]').forEach((button) => button.click())`)
  await sleep(SETTLE_MS)
  const names = await evaluate(`(() => { const rows = [...${RUNS_JS}[0].querySelectorAll('[data-testid="activity-row"]')]; return [...(rows[4]?.querySelectorAll('ul li') ?? [])].map((item) => item.textContent.trim()) })()`)
  check(`${label}: a lista da linha de tarefas traz os nomes reais, na ordem de criação`, sameJson(names, CAPTURE_TASK_NAMES), names)
}

async function run() {
  mkdirSync(OUT_DIR, { recursive: true })
  resetFake()
  try {
    await selectBaseProject(evaluate)
  } catch (error) {
    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join(OUT_DIR, 'falha-preparo.png'), Buffer.from(data, 'base64'))
    console.log(await evaluate(`document.body.innerText.slice(0, 600) + ' || forms=' + document.querySelectorAll('form').length + ' inputs=' + [...document.querySelectorAll('input')].map((i) => i.getAttribute('role') + ':' + i.getAttribute('aria-label')).join(',')`))
    throw error
  }
  await dismissProfileDialog()
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)

  const captureSamples = await runTurn(CAPTURE_REQUEST)
  await checkCaptureLive(captureSamples)
  checkPending(captureSamples, 'captura')
  await verifyCaptureRows('depois da mensagem')

  const workSamples = await runTurn(WORK_REQUEST)
  const thinking = checkPending(workSamples, `trabalhe ${WORK_SECONDS}s`)
  checkClock(thinking, `trabalhe ${WORK_SECONDS}s`)
  const [, work] = await runs()
  check('depois do turno: a atividade final mostra "Pensou por m:ss" (mesmo formato do relógio)', FINAL_THINKING_RE.test(work?.thinking ?? ''), work)

  await reloadToConversations()
  await verifyCaptureRows('recarregado (lido do banco)')

  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, EVIDENCE_NAME), Buffer.from(data, 'base64'))
}

function verifyDatabase() {
  const rows = kit.readDb(`SELECT activity FROM messages WHERE from_agent = '${AGENT}' AND activity IS NOT NULL ORDER BY id`)
  const first = JSON.parse(rows[0]?.activity ?? 'null')
  const kinds = (first?.tools ?? []).map((tool) => tool.detail?.kind ?? null)
  check('banco: a atividade gravada guarda o detalhe estruturado (read, found, created, created, updated)', sameJson(kinds, ['read', null, 'found', null, 'created', 'created', 'updated'].map((kind) => kind)), kinds)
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
