// Rodada real do MCP (Claude de verdade, pela assinatura). Uso (via mcp-real-rodar.sh): node e2e/mcp-real.cdp.mjs <pre|run|post|report> <fake>
// O CLI falso só repassa ao claude real e guarda uma cópia do stream em fake/real-stream.jsonl (de onde sai o usage).
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-mcp-real'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2emcpreal'
const FAKE_DIR = join(OUT_DIR, 'fake')
const STREAM_PATH = join(FAKE_DIR, 'real-stream.jsonl')
const TOKENS_PATH = join(OUT_DIR, 'tokens.txt')
const MCP_CONFIG_DIR = join(process.env.PERSIST_DATA_DIR ?? '', 'mcp')

const SETTLE_MS = 400
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 300000
const TOKEN_POLL_MS = 500
const CARD_TITLE = 'Teste real MCP'
const REQUEST = `Use a ferramenta create_card do Vokia para criar um card de backlog com o título exato "${CARD_TITLE}". Depois responda só com o id do card.`
const TOOL_LINE = '$mcp__vokia__create_card'
const LOGS_TO_SCAN = ['rodar.log', 'tauri-fake.log', 'fake/fake-log.jsonl', 'fake/fake-sessions.jsonl', 'fake/real-stream.jsonl']
const EVIDENCE_NAME = 'mcp-real-final.png'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-mcp-real.md',
  title: 'Rodada real do MCP',
  scriptName: 'mcp-real.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/mcp-real-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')
const CONVERSATION_TAB = STORE('conversationTab')

const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const readTokens = () => (existsSync(TOKENS_PATH) ? readFileSync(TOKENS_PATH, 'utf8').split('\n').filter(Boolean) : [])
const leaks = (text) => readTokens().filter((token) => text.includes(token))

// A configuração com o token só existe enquanto a sessão da CLI vive: lê enquanto o turno roda.
function collectTokens() {
  if (!existsSync(MCP_CONFIG_DIR)) return
  const known = new Set(readTokens())
  for (const name of readdirSync(MCP_CONFIG_DIR)) {
    try {
      const config = JSON.parse(readFileSync(join(MCP_CONFIG_DIR, name), 'utf8'))
      const token = config.mcpServers.vokia.headers.Authorization.replace('Bearer ', '')
      if (!known.has(token)) writeFileSync(TOKENS_PATH, `${[...known, token].join('\n')}\n`)
      known.add(token)
    } catch {
      // Arquivo sendo gravado ou já apagado: a próxima leitura pega.
    }
  }
}

async function installEventLog() {
  await evaluate(`(() => {
    window.__events = []
    const internals = window.__TAURI_INTERNALS__
    const handler = internals.transformCallback((event) => window.__events.push(JSON.stringify(event.payload)))
    return internals.invoke('plugin:event|listen', { event: 'vokia://event', target: { kind: 'Any' }, handler })
  })()`)
}

const columnTitles = (column) =>
  evaluate(`[...(document.querySelector('section[aria-label="${column}"][role="listitem"]')?.querySelectorAll('article') ?? [])].map((card) => card.innerText)`)

async function run() {
  process.on('exit', (code) => console.log(`[mcp-real] saindo com código ${code}`))
  console.log('[mcp-real] run começou')
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(TOKENS_PATH, '')
  const project = await selectBaseProject(evaluate)
  console.log('[mcp-real] projeto base selecionado')
  await installEventLog()
  await evaluate(`${NAVIGATION}.goTo('backlog')`)
  await waitFor(`document.querySelector('[aria-label="Colunas do backlog"]')?.getAttribute('aria-busy') === 'false'`)

  const args = JSON.stringify({ text: REQUEST, to: 'ember', projectId: project.id })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  const deadline = Date.now() + TURN_TIMEOUT_MS
  let started = false
  for (;;) {
    collectTokens()
    const busy = await evaluate(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
    started ||= busy
    if (started && !busy) break
    if (Date.now() > deadline) throw new Error(`o turno real passou de ${TURN_TIMEOUT_MS} ms`)
    await sleep(TOKEN_POLL_MS)
  }
  await sleep(SETTLE_MS * 2)

  const listed = await invoke('list_backlog', { projectId: project.id })
  const card = listed.ok?.items.find((item) => item.title === CARD_TITLE)
  const reply = await evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'message' && entry.from === 'ember').map((entry) => entry.text).at(-1) ?? null`)
  check('2 banco: o card existe no projeto, com origem "agente" e dono ember', card?.origin === 'agente' && card.who === 'ember' && card.column === 'Backlog', listed)
  check('3 conversa: a mensagem traz "Card <id> criado: <título>."', card !== undefined && reply?.includes(`Card ${card.id} criado: ${CARD_TITLE}.`) === true, reply)
  check('4 backlog aberto: o card aparece em Backlog sem recarregar', (await waitUntil(async () => ((await columnTitles('Backlog')).some((text) => text.includes(CARD_TITLE)) ? true : null), UI_TIMEOUT_MS)) === true, await columnTitles('Backlog'))

  await evaluate(`${NAVIGATION}.openConversation()`)
  await waitFor(`[...document.querySelectorAll('aside li button')].some((button) => button.getAttribute('aria-label') === 'Console de Ember')`)
  await clickElement(`[...document.querySelectorAll('aside li button')].find((button) => button.getAttribute('aria-label') === 'Console de Ember')`)
  await waitFor(`document.querySelector('section[aria-label="Terminal de Ember"]')`)
  await sleep(SETTLE_MS)
  const terminal = await evaluate(`[...document.querySelectorAll('section[aria-label="Terminal de Ember"] li[data-kind="tool"]')].map((li) => li.textContent.trim())`)
  check('1 terminal: a linha $mcp__vokia__create_card aparece (a CLI chamou a ferramenta)', terminal.includes(TOOL_LINE), terminal)

  collectTokens()
  const terminalText = await evaluate(`document.querySelector('section[aria-label="Terminal de Ember"]').innerText`)
  await evaluate(`${CONVERSATION_TAB}.reset()`)
  await evaluate(`${TEAM}.showScreen({ kind: 'all' })`)
  await sleep(SETTLE_MS)
  const dom = await evaluate('document.body.innerText')
  const events = await evaluate(`window.__events.join('\\n')`)
  check('5 nenhum token no Terminal, na conversa (DOM) nem nos eventos do app', readTokens().length > 0 && leaks(terminalText).length === 0 && leaks(dom).length === 0 && leaks(events).length === 0, { tokens: readTokens().length })

  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, EVIDENCE_NAME), Buffer.from(data, 'base64'))
}

function usageOfStream() {
  if (!existsSync(STREAM_PATH)) return null
  const lines = readFileSync(STREAM_PATH, 'utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => {
      try {
        return JSON.parse(line)
      } catch {
        return null
      }
    })
    .filter(Boolean)
  const init = lines.find((line) => line.type === 'system' && line.subtype === 'init')
  const results = lines.filter((line) => line.type === 'result')
  return { init, results }
}

function verifyAfterRun() {
  const tokens = readTokens()
  const hits = []
  for (const name of LOGS_TO_SCAN) {
    const path = join(OUT_DIR, name)
    if (!existsSync(path)) continue
    const text = readFileSync(path, 'utf8')
    for (const token of tokens) if (text.includes(token)) hits.push(`${name}: ${token.slice(0, 6)}…`)
  }
  check('5 nenhum token nos logs do app, do runner, do CLI falso nem no stream real', tokens.length > 0 && hits.length === 0, hits)
  const dumpHits = kit
    .readDb(`SELECT name FROM sqlite_master WHERE type = 'table'`)
    .map((row) => row.name)
    .filter((table) => kit.readDb(`SELECT * FROM "${table}"`).map((row) => JSON.stringify(row)).join('\n').split('\n').some((row) => tokens.some((token) => row.includes(token))))
  check('5 nenhum token em nenhuma tabela do banco', dumpHits.length === 0, dumpHits)

  const stream = usageOfStream()
  const version = execFileSync(process.env.FAKE_CLAUDE_REAL, ['--version'], { encoding: 'utf8' }).trim()
  const sessionResults = (stream?.results ?? []).map((result) => ({ turns: result.num_turns, usage: result.usage, cost: result.total_cost_usd, error: result.is_error }))
  const mcp = stream?.init?.mcp_servers
  const notes = [
    '## Rodada real',
    '',
    `- CLI: ${version}`,
    `- Servidores MCP no init do stream: ${JSON.stringify(mcp)}`,
    `- Ferramentas MCP no init: ${JSON.stringify((stream?.init?.tools ?? []).filter((name) => name.startsWith('mcp__')))}`,
    `- Resultados da sessão (usage do stream): \`${JSON.stringify(sessionResults)}\``,
    '',
  ].join('\n')
  writeFileSync(join(OUT_DIR, 'notas-finais.md'), notes)
  check('6 o stream real foi guardado e traz o usage da sessão', sessionResults.length > 0 && sessionResults.every((result) => result.usage !== undefined) && sameJson(mcp?.map((server) => server.status), ['connected']), { sessionResults, mcp })
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
  if (MODE === 'pre') {
    resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    return
  }
  if (MODE === 'post') return verifyAfterRun()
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
