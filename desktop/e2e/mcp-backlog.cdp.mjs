// E2E do backlog pelo MCP (MCP-5). Uso (via mcp-backlog-rodar.sh): node e2e/mcp-backlog.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real, servidor MCP real e CLI falso: o comando "ferramenta <nome> <json>" faz o POST /mcp com o token do --mcp-config (M13).
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-mcp-backlog'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2emcp'
const FAKE_DIR = join(OUT_DIR, 'fake')
const TOKENS_PATH = join(FAKE_DIR, 'tokens.txt')
const TOOLS_LIST_PATH = join(FAKE_DIR, 'tools-list.json')
const fake = fakeCli(FAKE_DIR)

const SETTLE_MS = 400
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 60000
const RELOAD_TIMEOUT_MS = 20000
const CHARS_PER_TOKEN = 4
const TOKEN_GROWTH_LIMIT_PERCENT = 10
const PRE_MCP_COMMIT = 'c10bedd^'
const PROMPTS_PATH = 'src-tauri/src/orchestrator/prompts.rs'
const PROJECT_B_NAME = 'Projeto B do MCP'
const PROJECT_B_FOLDER = join(tmpdir(), 'vokia-e2e-mcp-projeto-b')
const WRONG_TOKEN_STATUS = 'HTTP 401'
const FIRST_TITLE = 'Revisar login'
const FIRST_DESCRIPTION = 'Checar o token'
const VEXA_TITLE = 'Do Vexa'
const EVIDENCE_NAME = 'mcp-backlog-final.png'
const LOGS_TO_SCAN = ['rodar.log', 'tauri-fake.log', 'fake/fake-log.jsonl', 'fake/fake-sessions.jsonl']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-mcp-backlog.md',
  title: 'Backlog pelo MCP (MCP-5)',
  scriptName: 'mcp-backlog.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/mcp-backlog-rodar.sh fake',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')
const CONSOLE = STORE('console')
const CONVERSATION_TAB = STORE('conversationTab')

const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const projectOf = () => evaluate(`${PROJECTS}.selected.id`)
const readTokens = () => (existsSync(TOKENS_PATH) ? readFileSync(TOKENS_PATH, 'utf8').split('\n').filter(Boolean) : [])
const leaks = (text) => readTokens().filter((token) => text.includes(token))
const call = (name, args) => `ferramenta ${name} ${JSON.stringify(args)}`

async function installEventLog() {
  await evaluate(`(() => {
    window.__events = []
    const internals = window.__TAURI_INTERNALS__
    const handler = internals.transformCallback((event) => window.__events.push(JSON.stringify(event.payload)))
    return internals.invoke('plugin:event|listen', { event: 'vokia://event', target: { kind: 'Any' }, handler })
  })()`)
}
const backlogEvents = () => evaluate(`window.__events.map((raw) => JSON.parse(raw)).filter((event) => event.type === 'backlog-changed').map((event) => event.projectId)`)
const allEventsText = () => evaluate(`window.__events.join('\\n')`)

async function runTurn(text, { to = 'ember', projectId } = {}) {
  const args = JSON.stringify({ text, to, projectId: projectId ?? (await projectOf()) })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
  await sleep(SETTLE_MS * 2)
  await waitFor(`Object.values(${TEAM}.states).every((state) => state === 'idle')`, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

const feedFrom = (agent) => evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'message' && entry.from === '${agent}').map((entry) => entry.text)`)
const lastFrom = async (agent) => (await feedFrom(agent)).at(-1) ?? null

async function tool(name, args, { agent = 'ember', wrongToken = false, projectId } = {}) {
  const text = wrongToken ? call(name, args).replace('ferramenta ', 'ferramenta@tokenerrado ') : call(name, args)
  await runTurn(text, { to: agent, projectId })
  return lastFrom(agent)
}

async function items(projectId) {
  const listed = await invoke('list_backlog', { projectId: projectId ?? (await projectOf()) })
  if (listed.err !== undefined) throw new Error(`list_backlog falhou: ${JSON.stringify(listed.err)}`)
  return listed.ok.items
}
const columnOf = async (id) => (await items()).find((card) => card.id === id)?.column ?? null
const titlesOf = (cards) => cards.map((card) => card.title)

const columnTitles = (column) =>
  evaluate(`[...(document.querySelector('section[aria-label="${column}"][role="listitem"]')?.querySelectorAll('article') ?? [])].map((card) => card.innerText)`)
const pageHas = async (column, title) => (await columnTitles(column)).some((text) => text.includes(title))
const waitCardIn = (column, title) => waitUntil(async () => ((await pageHas(column, title)) ? true : null), UI_TIMEOUT_MS)
const openBacklogPage = async () => {
  await evaluate(`${NAVIGATION}.goTo('backlog')`)
  await waitFor(`document.querySelector('[aria-label="Colunas do backlog"]')?.getAttribute('aria-busy') === 'false'`, RELOAD_TIMEOUT_MS)
}

async function refused(label, name, args, phrase, options) {
  const before = titlesOf(await items(options?.projectId))
  const eventsBefore = (await backlogEvents()).length
  const reply = await tool(name, args, options)
  check(`${label}: a conversa mostra o erro "${phrase}"`, reply === `Erro de ${name}: ${phrase}`, reply)
  check(`${label}: nada é gravado e nenhum evento backlog-changed sai`, sameJson(titlesOf(await items(options?.projectId)), before) && (await backlogEvents()).length === eventsBefore, titlesOf(await items(options?.projectId)))
}

async function run() {
  fake.reset({})
  const project = await selectBaseProject(evaluate)
  await installEventLog()
  await openBacklogPage()
  await runTurn('ferramentas')

  const listed = JSON.parse(readFileSync(TOOLS_LIST_PATH, 'utf8'))
  const moveColumns = listed.find((definition) => definition.name === 'move_card')?.inputSchema.properties.column.enum
  check('tools/list real traz as 4 ferramentas e o enum de move_card não tem Ready', sameJson(listed.map((definition) => definition.name), ['list_backlog', 'read_card', 'create_card', 'move_card']) && Array.isArray(moveColumns) && !moveColumns.includes('Ready'), moveColumns)

  const created = await tool('create_card', { title: FIRST_TITLE, description: FIRST_DESCRIPTION })
  const card = (await items()).find((item) => item.title === FIRST_TITLE)
  check('1 criar: o card nasce em Backlog, do agente, com a descrição e a atividade', card?.column === 'Backlog' && card.origin === 'agente' && card.who === 'ember' && card.description === FIRST_DESCRIPTION && card.activity[0].text === 'Ember criou o card na conversa.', card)
  check('1 criar: a mensagem traz o resultado da ferramenta e a confirmação do app no fim', created?.startsWith(`Resultado de create_card: Card ${card?.id} criado: ${FIRST_TITLE}.`) === true && created.endsWith(`Card ${card?.id} criado: ${FIRST_TITLE}.`), created)
  check('1 criar: o card aparece na coluna Backlog da página aberta, sem recarregar', (await waitCardIn('Backlog', FIRST_TITLE)) === true, await columnTitles('Backlog'))
  check('1 criar: um evento backlog-changed com o projeto da troca', sameJson(await backlogEvents(), [project.id]), await backlogEvents())
  const id = card.id

  const moved = await tool('move_card', { id, column: 'in progress' })
  check('2 mover: a ferramenta aceita coluna em minúsculas e a página mostra o card em In progress', (await columnOf(id)) === 'In progress' && (await waitCardIn('In progress', FIRST_TITLE)) === true && !(await pageHas('Backlog', FIRST_TITLE)) && moved?.includes(`Card ${id} movido para In progress.`) === true, { moved, progress: await columnTitles('In progress') })

  const listing = await tool('list_backlog', {})
  check('3 list_backlog devolve o card criado, na coluna atual, com dono e origem', listing === `Resultado de list_backlog: ${id} | ${FIRST_TITLE} | In progress | ember | agente`, listing)

  const eventsBeforeRefusals = (await backlogEvents()).length
  await refused('4 Ready', 'move_card', { id, column: 'Ready' }, 'Agente não move card para Ready.')
  check('4 Ready: o card continua em In progress', (await columnOf(id)) === 'In progress', await columnOf(id))

  await tool('create_card', { title: VEXA_TITLE }, { agent: 'vexa' })
  const vexaCard = (await items()).find((item) => item.title === VEXA_TITLE)
  const titlesNow = titlesOf(await items())
  await refused('5 card alheio', 'move_card', { id: vexaCard.id, column: 'In progress' }, `O card ${vexaCard.id} não é seu nem do pedido atual.`)
  check('5 card alheio: o card do Vexa continua em Backlog', (await columnOf(vexaCard.id)) === 'Backlog', await columnOf(vexaCard.id))
  await refused('6 id inexistente', 'move_card', { id: 'item-999', column: 'Done' }, 'O item item-999 não existe no backlog deste projeto.')
  await refused('7 título duplicado', 'create_card', { title: `  ${FIRST_TITLE.toUpperCase()} ` }, `Já existe o card ${id} com esse título.`)
  check('4 a 7: as recusas não somaram nenhum card nem evento além do card do Vexa', sameJson(titlesOf(await items()), titlesNow) && (await backlogEvents()).length === eventsBeforeRefusals + 1, await backlogEvents())

  const eventsBeforeWrong = (await backlogEvents()).length
  const wrong = await tool('create_card', { title: 'Nunca gravado' }, { wrongToken: true })
  check('8 token errado: o fake recebe 401 e nada é gravado', wrong === `Falha de create_card: ${WRONG_TOKEN_STATUS}` && !titlesOf(await items()).includes('Nunca gravado') && (await backlogEvents()).length === eventsBeforeWrong, wrong)
  const alive = await tool('create_card', { title: 'Depois do 401' })
  check('8 token errado: o app segue vivo e a próxima chamada com o token certo grava', alive?.includes('criado: Depois do 401.') === true && titlesOf(await items()).includes('Depois do 401') && (await evaluate('1 + 1')) === 2, alive)

  await verifyProjectB(project.id)

  await openTerminalOfEmber()
  const terminal = await evaluate(`[...document.querySelectorAll('section[aria-label="Terminal de Ember"] li[data-kind="tool"]')].map((li) => li.textContent.trim())`)
  check('9 terminal: as linhas das ferramentas aparecem como mcp__vokia__<ferramenta>, na ordem das chamadas', sameJson(terminal.slice(0, 3), ['$mcp__vokia__create_card', '$mcp__vokia__move_card', '$mcp__vokia__list_backlog']), terminal)
  check('9 terminal: nenhuma linha do terminal tem o token', leaks(terminal.join('\n')).length === 0, terminal)
  await evaluate(`${CONVERSATION_TAB}.reset()`)
  await evaluate(`${TEAM}.showScreen({ kind: 'all' })`)

  const dom = await evaluate('document.body.innerText')
  const consoleStore = await evaluate(`JSON.stringify(${CONSOLE}.entriesOf('ember'))`)
  check('10 nenhum token no DOM, nos eventos do app nem no store do console', readTokens().length > 0 && leaks(dom).length === 0 && leaks(await allEventsText()).length === 0 && leaks(consoleStore).length === 0, { tokens: readTokens().length })

  await verifyReopen(id)

  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, EVIDENCE_NAME), Buffer.from(data, 'base64'))
}

async function openTerminalOfEmber() {
  await evaluate(`${NAVIGATION}.openConversation()`)
  await waitFor(`[...document.querySelectorAll('aside li button')].some((button) => button.getAttribute('aria-label') === 'Console de Ember')`)
  await clickElement(`[...document.querySelectorAll('aside li button')].find((button) => button.getAttribute('aria-label') === 'Console de Ember')`)
  await waitFor(`document.querySelector('section[aria-label="Terminal de Ember"]')`)
  await sleep(SETTLE_MS)
}

async function verifyProjectB(projectAId) {
  mkdirSync(PROJECT_B_FOLDER, { recursive: true })
  const created = await invoke('create_project', { input: { name: PROJECT_B_NAME, symbol: 'folder', description: '', origin: { kind: 'folder', path: PROJECT_B_FOLDER } } })
  if (created.err !== undefined) throw new Error(`create_project falhou: ${JSON.stringify(created.err)}`)
  const projectB = created.ok.id
  const inB = { projectId: projectB }
  const aBefore = titlesOf(await items(projectAId))

  const empty = await tool('list_backlog', {}, inB)
  const missing = await tool('read_card', { id: 'item-1' }, inB)
  check('11 projeto B: list_backlog responde "Nenhum card." e read_card do id do A não existe no B', empty === 'Resultado de list_backlog: Nenhum card.' && missing === 'Erro de read_card: O item item-1 não existe no backlog deste projeto.', { empty, missing })

  await tool('create_card', { title: 'Só do B', project_id: projectAId, projectId: projectAId, agent: 'vexa' }, inB)
  const inBCards = await items(projectB)
  check('11 projeto B: project_id e agent nos argumentos são ignorados (o card cai no B, do Ember)', sameJson(titlesOf(inBCards), ['Só do B']) && inBCards[0].who === 'ember' && sameJson(titlesOf(await items(projectAId)), aBefore), { b: titlesOf(inBCards), a: titlesOf(await items(projectAId)) })
}

async function verifyReopen(id) {
  const before = await items()
  await evaluate('location.reload()')
  await sleep(SETTLE_MS * 4)
  await waitForAppMount()
  await waitFor(`${PROJECTS}.projects.some((project) => project.selected)`, RELOAD_TIMEOUT_MS)
  await openBacklogPage()
  const after = await items()
  const first = after.find((item) => item.id === id)
  check('12 reabrir: cards e origem "agente" continuam', sameJson(titlesOf(after), titlesOf(before)) && after.every((item) => item.origin === 'agente'), titlesOf(after))
  check('12 reabrir: a atividade de criação e de movimento continua no card', first?.activity.some((entry) => entry.text === 'Ember criou o card na conversa.') && first.activity.some((entry) => entry.text === 'Ember moveu de Backlog para In progress.'), first?.activity)
  await sleep(SETTLE_MS * 4)
  check('12 reabrir: a página mostra o card em In progress', (await waitCardIn('In progress', FIRST_TITLE)) === true, await columnTitles('In progress'))
}

function scanLogs() {
  const tokens = readTokens()
  const hits = []
  for (const name of LOGS_TO_SCAN) {
    const path = join(OUT_DIR, name)
    if (!existsSync(path)) continue
    const text = readFileSync(path, 'utf8')
    for (const token of tokens) if (text.includes(token)) hits.push(`${name}: ${token.slice(0, 6)}…`)
  }
  return hits
}

function scanDatabase() {
  const tokens = readTokens()
  const tables = kit.readDb(`SELECT name FROM sqlite_master WHERE type = 'table'`).map((row) => row.name)
  return tables.filter((table) => {
    const dump = kit.readDb(`SELECT * FROM "${table}"`).map((row) => JSON.stringify(row)).join('\n')
    return tokens.some((token) => dump.includes(token))
  })
}

const RULE_RE = /const (CARD_RULE|TOOLS_RULE): &str =\s*"((?:[^"\\]|\\.)*)"/s
const tokensOf = (chars) => Math.ceil(chars / CHARS_PER_TOKEN)

function measureTokens() {
  const before = RULE_RE.exec(execFileSync('git', ['show', `${PRE_MCP_COMMIT}:desktop/${PROMPTS_PATH}`], { encoding: 'utf8', maxBuffer: 1 << 24 }))[2]
  const after = RULE_RE.exec(readFileSync(PROMPTS_PATH, 'utf8'))[2]
  const definitions = JSON.stringify(JSON.parse(readFileSync(TOOLS_LIST_PATH, 'utf8')))
  const beforeTokens = tokensOf(before.length)
  const afterTokens = tokensOf(after.length + definitions.length)
  const growth = Math.round(((afterTokens - beforeTokens) / beforeTokens) * 100)
  const note = [
    '## Medição de tokens de entrada (M10)',
    '',
    `Estimativa estática (${CHARS_PER_TOKEN} caracteres por token), só da parte que mudou no turno; o \`usage\` real exige a CLI real, que a etapa não roda.`,
    '',
    `- Antes (regra \`#card\` em \`CARD_RULE\`): ${before.length} caracteres, ~${beforeTokens} tokens.`,
    `- Depois (\`TOOLS_RULE\` ${after.length} caracteres + definições das 4 ferramentas ${definitions.length} caracteres): ~${afterTokens} tokens.`,
    `- Diferença: ${afterTokens - beforeTokens >= 0 ? '+' : ''}${afterTokens - beforeTokens} tokens por turno (${growth >= 0 ? '+' : ''}${growth}% sobre a regra antiga). Limite do plano para enxugar: ${TOKEN_GROWTH_LIMIT_PERCENT}% do total do turno.`,
    '- A volta extra de `ToolSearch` (M17) não entra na estimativa estática.',
    '',
  ].join('\n')
  writeFileSync(join(OUT_DIR, 'notas-finais.md'), note)
  return { beforeTokens, afterTokens, growth }
}

function verifyAfterRun() {
  const logHits = scanLogs()
  check('13 nenhum token nos logs do app, do runner e do CLI falso', readTokens().length > 0 && logHits.length === 0, logHits)
  const tablesWithToken = scanDatabase()
  check('13 nenhum token em nenhuma tabela do banco', tablesWithToken.length === 0, tablesWithToken)
  const rows = kit.readDb(`SELECT title, "column", who, origin FROM backlog_items ORDER BY project_id, position`)
  check('14 banco: só os cards esperados e nenhum recusado', sameJson(rows.map((row) => row.title), [FIRST_TITLE, VEXA_TITLE, 'Depois do 401', 'Só do B']) && rows.every((row) => row.origin === 'agente') && rows.every((row) => row.column !== 'Ready'), rows)
  const measured = measureTokens()
  check('15 medição de tokens registrada em notas-finais.md', measured.beforeTokens > 0 && measured.afterTokens > 0, measured)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
  if (MODE === 'pre') {
    resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    writeFileSync(TOKENS_PATH, '')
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
