// Roteiro de recursos. Comandos: pre|run|post <fase>, report. Chamado por recursos-rodar.sh.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createKit } from './apoio-fases.mjs'
import { createCdp, createInvoke, dismissCornerOverlays, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { findApp, isMinimized, isRunning, measure, priorityOf, restoreWindow, watchCompilers, writeCargoProject } from './recursos-medidas.mjs'
import { STORE } from './store-acessor.mjs'

const [command, phase] = process.argv.slice(2)
const OUT = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-recursos'
const MEASURES_PATH = join(OUT, 'medidas.json')
const SAMPLE_MS = 8000
const SETTLE_MS = 3000
const TERMINALS = 5
const BUILDS = 4
const BUILD_TIMEOUT_MS = 180000
const RUN_TIMEOUT_MS = 420000
// Prazo mínimo aceito pelo app, mais uma volta da varredura (1 min) e folga.
const SHORTEST_LIMIT_MINUTES = 15
const HIBERNATION_TIMEOUT_MS = (SHORTEST_LIMIT_MINUTES + 2) * 60000
const HIDDEN_CPU_LIMIT = 3
const SCRIPT_DIR = import.meta.dirname.replaceAll('\\', '/')
const TERMINAL_STORE = STORE('ptyTerminals')
const FINISHED_TURN = [
  { type: 'user', message: { content: 'oi' } },
  { type: 'assistant', message: { stop_reason: 'end_turn', content: [{ type: 'text', text: 'pronto' }] } },
].map((entry) => JSON.stringify(entry)).join('\n')

const kit = createKit({
  identifier: process.env.IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT,
  phase,
  resultPath: join(OUT, 'RESULTADO.md'),
  title: 'Uso de recursos',
  scriptName: 'recursos.cdp.mjs',
  runCommand: 'bash e2e/recursos-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const invoke = createInvoke(cdp.evaluate)

function record(values) {
  const known = existsSync(MEASURES_PATH) ? JSON.parse(readFileSync(MEASURES_PATH, 'utf8')) : {}
  writeFileSync(MEASURES_PATH, `${JSON.stringify({ ...known, ...values }, null, 2)}\n`)
  console.log(JSON.stringify(values))
}

async function invokeOk(name, args) {
  const reply = await invoke(name, args)
  if (reply.err !== undefined) throw new Error(`${name} falhou: ${JSON.stringify(reply.err)}`)
  return reply.ok
}

async function openTerminal(request) {
  const session = await cdp.evaluate(`${TERMINAL_STORE}.spawn(${JSON.stringify(request)})`)
  if (!session) throw new Error(`terminal não abriu: ${await cdp.evaluate(`${TERMINAL_STORE}.error`)}`)
  return session
}

async function openShells(count, commandOf) {
  const sessions = []
  for (let index = 0; index < count; index += 1) sessions.push(await openTerminal({ providerId: 'shell' }))
  await sleep(SETTLE_MS)
  for (const [index, session] of sessions.entries()) await invokeOk('pty_write', { id: session.id, data: `${commandOf(index)}\r` })
  return sessions
}

async function screenshot(name) {
  const { data } = await cdp.send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT, `${name}.png`), Buffer.from(data, 'base64'))
}

async function closeTerminals(sessions) {
  for (const session of sessions) await cdp.evaluate(`${TERMINAL_STORE}.kill('${session.id}')`)
}

// O mesmo comando do botão de minimizar da barra do app.
async function minimize() {
  await invokeOk('plugin:window|minimize', { label: 'main' })
}

async function measureWindow(appPid) {
  const values = await measure(appPid, SAMPLE_MS)
  return { ...values, minimized: isMinimized(), page: await cdp.evaluate('document.visibilityState') }
}

async function usage(appPid) {
  await sleep(SETTLE_MS)
  const idle = await measureWindow(appPid)
  const sessions = await openShells(TERMINALS, () => `node ${SCRIPT_DIR}/recursos-saida.mjs`)
  await sleep(SETTLE_MS)
  const terminals = await measureWindow(appPid)
  await screenshot('terminais')
  await minimize()
  await sleep(SETTLE_MS)
  const terminalsMinimized = await measureWindow(appPid)
  restoreWindow()
  await sleep(SETTLE_MS)
  await screenshot('terminais-restaurados')
  const panes = await cdp.evaluate(`[...document.querySelectorAll('.xterm')].map((pane) => ({ canvases: pane.querySelectorAll('canvas').length, overflow: pane.querySelector('.xterm-screen').offsetWidth - pane.parentElement.clientWidth }))`)
  kit.check('os terminais voltam com WebGL e cabem no painel', panes.length === TERMINALS && panes.every((pane) => pane.canvases > 0 && pane.overflow <= 0), panes)
  const drawn = await cdp.evaluate(`document.visibilityState`)
  kit.check('a janela restaurada volta a desenhar', drawn === 'visible', drawn)
  await closeTerminals(sessions)
  await minimize()
  await sleep(SETTLE_MS)
  const idleMinimized = await measureWindow(appPid)
  restoreWindow()
  record({ idle, terminals, terminalsMinimized, idleMinimized })
  kit.check('minimizar deixa a página oculta', [terminalsMinimized, idleMinimized].every((item) => item.minimized && item.page === 'hidden'), { terminalsMinimized, idleMinimized })
  kit.check(`janela minimizada e parada usa menos de ${HIDDEN_CPU_LIMIT}% de um núcleo`, idleMinimized.cpuPercentOfCore < HIDDEN_CPU_LIMIT, idleMinimized)
}

async function builds() {
  const root = join(process.env.CARGO_TARGET_DIR, 'builds-recursos')
  const dirs = Array.from({ length: BUILDS }, (_, index) => join(root, `b${index}`).replaceAll('\\', '/'))
  dirs.forEach(writeCargoProject)
  const run = async (selected) => {
    const doneFiles = selected.map((dir) => `${dir}/fim.txt`)
    for (const dir of selected) for (const old of ['fim.txt', 'alvo']) rmSync(join(dir, old), { recursive: true, force: true })
    const stopWatching = watchCompilers(root)
    const startedAt = performance.now()
    const sessions = await openShells(selected.length, (index) =>
      `cargo build --offline --manifest-path ${selected[index]}/Cargo.toml --target-dir ${selected[index]}/alvo; Set-Content ${doneFiles[index]} $LASTEXITCODE`)
    const finished = await waitUntil(() => doneFiles.every((file) => existsSync(file)), BUILD_TIMEOUT_MS)
    const seconds = Number(((performance.now() - startedAt - SETTLE_MS) / 1000).toFixed(1))
    const peak = stopWatching()
    await screenshot(`compilar-${selected.length}`)
    await closeTerminals(sessions)
    const codes = finished ? doneFiles.map((file) => readFileSync(file, 'utf8').trim()) : []
    kit.check(`${selected.length} build(s) terminam sem erro`, finished && codes.every((code) => code === '0'), codes)
    return { seconds, peakCompilers: peak.compilers, peakCompilerMemoryMb: peak.memoryMb }
  }
  record({ oneBuild: await run(dirs.slice(0, 1)), fourBuilds: await run(dirs) })
}

function transcriptPath(cwd, sessionId) {
  const dir = join(process.env.CLAUDE_CONFIG_DIR, 'projects', cwd.trim().replace(/[^a-zA-Z0-9-]/g, '-'))
  mkdirSync(dir, { recursive: true })
  return join(dir, `${sessionId}.jsonl`)
}

async function hibernation() {
  const project = await selectBaseProject(cdp.evaluate, { composer: false })
  const cwd = project.path ?? project.folder
  const pinned = await openTerminal({ providerId: 'claude', cwd })
  const idle = await openTerminal({ providerId: 'claude', cwd })
  await cdp.evaluate(`${TERMINAL_STORE}.setKeepAwake('${pinned.id}', true)`)
  await sleep(SETTLE_MS)
  kit.check('o agente do terminal roda abaixo da prioridade normal', priorityOf(idle.pid) === 'BelowNormal', priorityOf(idle.pid))
  for (const session of [pinned, idle]) writeFileSync(transcriptPath(session.cwd, session.cliSessionId), FINISHED_TURN)
  await invokeOk('set_setting', { key: 'terminal_hibernation_minutes', value: String(SHORTEST_LIMIT_MINUTES) })
  const badge = `document.querySelectorAll('[data-testid="pty-pane-hibernated"]').length`
  const asleep = await waitUntil(() => cdp.evaluate(`${badge} === 1`), HIBERNATION_TIMEOUT_MS)
  await screenshot('hibernado')
  kit.check('só o terminal não fixado hiberna e mostra o aviso', asleep, await cdp.evaluate(`JSON.stringify(${TERMINAL_STORE}.sessions)`))
  kit.check('o processo hibernado saiu e o fixado continua', !isRunning(idle.pid) && isRunning(pinned.pid))
  await cdp.clickElement(`document.querySelector('[data-testid="pty-pane-hibernated"]').closest('[data-testid="pty-terminal-pane"]').querySelector('.xterm-screen')`)
  const awake = await waitUntil(() => cdp.evaluate(`${TERMINAL_STORE}.sessions.find((session) => session.id === '${idle.id}' && !session.hibernated && session.pid)`), 10000)
  await sleep(SETTLE_MS)
  await screenshot('acordado')
  kit.check('clicar retoma a mesma conversa', awake?.command.includes(`--resume ${idle.cliSessionId}`), awake)
}

async function pagesAndLanguage() {
  const failures = []
  await cdp.send('Runtime.enable')
  cdp.on('Runtime.exceptionThrown', ({ exceptionDetails }) => failures.push(exceptionDetails.exception?.description ?? exceptionDetails.text))
  await invokeOk('set_setting', { key: 'app_language', value: 'en-US' })
  await cdp.evaluate('location.reload()')
  await sleep(SETTLE_MS)
  await cdp.waitForAppMount()
  await dismissCornerOverlays(cdp.evaluate)
  const language = await cdp.evaluate('document.documentElement.lang')
  await screenshot('ingles')
  kit.check('o inglês carrega sob demanda antes de a tela montar', language === 'en-US', language)
  kit.check('nenhum erro de página', failures.length === 0, failures)
}

async function run() {
  // A página recarrega logo que o Vite responde, e uma avaliação em curso nessa hora nunca devolve resposta.
  await sleep(SETTLE_MS)
  await cdp.connect()
  await cdp.waitForAppMount()
  await dismissCornerOverlays(cdp.evaluate)
  const appPid = findApp()
  if (!appPid) throw new Error('vokia.exe do teste não encontrado')
  if (phase === 'uso') await usage(appPid)
  else if (phase === 'compilar') await builds()
  else {
    await hibernation()
    await pagesAndLanguage()
  }
  cdp.close()
}

if (command === 'pre') kit.resetDataDir()
else if (command === 'run') {
  const limit = phase === 'hibernar' ? HIBERNATION_TIMEOUT_MS + RUN_TIMEOUT_MS : RUN_TIMEOUT_MS
  const expired = sleep(limit).then(() => { throw new Error(`o roteiro passou de ${limit} ms`) })
  await Promise.race([run(), expired]).catch((error) => {
    kit.check('o roteiro chega ao fim', false, String(error.stack))
    process.exitCode = 1
  })
  process.exit()
} else if (command === 'report') kit.report()
