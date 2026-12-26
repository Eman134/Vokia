// Etapa 0 do plano "Pré-carregar sessões dos agentes principais": captura o argv, o cwd e o papel REAIS que o app usa em LiveSession::open.
// Uso (via precarga-argv-rodar.sh): node e2e/precarga-argv.cdp.mjs <pre|run|post|report>. O CLI falso registra argv/cwd/papel de cada sessão viva.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-precarga-argv'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e57'
const REPO_ROOT = join(import.meta.dirname, '..', '..')
const PROJECT_NAME = 'Teste'
const PROJECT_SYMBOL = 'folder'
const COUNT_REQUEST = '@ember conte até 4 alternadamente com o vexa'
const REQUEST_TIMEOUT_MS = 90000
const SETTLE_MS = 1500
export const CAPTURE_FILE = join(OUT_DIR, 'argv-real.json')

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: 'argv',
  resultPath: 'e2e/RESULTADO-precarga-argv.md',
  title: 'Captura do argv real de LiveSession::open',
  scriptName: 'precarga-argv.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/precarga-argv-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, waitForAppMount } = cdp

async function run() {
  await cdp.connect()
  try {
    await waitForAppMount()
    const created = await invoke('create_project', { input: { name: PROJECT_NAME, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: REPO_ROOT } } })
    if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
    const selected = await invoke('select_project', { id: created.ok.id })
    if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
    await evaluate(`${STORE('projects')}.load()`)
    mkdirSync(FAKE_DIR, { recursive: true })
    writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
    writeFileSync(join(FAKE_DIR, 'fake-config.json'), '{}')
    const sent = await invoke('send_request', { text: COUNT_REQUEST, to: 'ember', projectId: created.ok.id })
    check('pedido de revezamento aceito', sent.err === undefined, sent)
    const logFile = join(FAKE_DIR, 'fake-log.jsonl')
    const lives = await waitUntil(async () => {
      const idle = await evaluate(`Object.values(${STORE('team')}.states).every((state) => state === 'idle')`)
      const entries = existsSync(logFile) ? readFileSync(logFile, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : []
      const live = entries.filter((entry) => entry.live === true)
      return idle && live.length >= 2 ? live : null
    }, REQUEST_TIMEOUT_MS)
    await sleep(SETTLE_MS)
    check('duas sessões vivas (stream-json) registradas', lives !== null, lives)
    if (lives !== null) {
      const sessions = lives.filter((entry, index, all) => all.findIndex((other) => other.role === entry.role) === index)
      writeFileSync(CAPTURE_FILE, JSON.stringify(sessions.map(({ argv, cwd, role, resume }) => ({ argv, cwd, role, resume })), null, 2))
      check('argv capturado inclui --input-format stream-json e --append-system-prompt', sessions.every((entry) => entry.argv.includes('stream-json') && entry.argv.includes('--permission-prompt-tool')), sessions.map((entry) => entry.argv))
    }
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await run().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
