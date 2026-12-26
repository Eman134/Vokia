// E2E da Etapa 6B (configurações no SQLite). Uso (via configuracoes-rodar.sh): node e2e/configuracoes.cdp.mjs <pre|run|post> <fase>
// pre/post mexem no diretório de dados com o app fechado; run fala com o app aberto por CDP.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { createCdp, sleep } from './cdp-comum.mjs'
import { DB_FILE, createKit, sameJson, sha256 } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e6b'
const OUT_DIR = process.env.PERSIST_OUT_DIR
const DATA_DIR = process.env.PERSIST_DATA_DIR
const SETTLE_MS = 300
const POLL_MS = 250
const WAIT_TIMEOUT_MS = 20000
const THEME_KEY = 'theme'
const SCHEMA_VERSIONS = [{ version: 1 }, { version: 2 }]
const SAVE_ERROR_PREFIX = 'Não foi possível salvar o tema'
const CORRUPT_CONTENT = 'isto não é um banco SQLite, é texto qualquer. '.repeat(40)
const BACKUP_DB = join(OUT_DIR, 'banco-fresh-backup.db')
const V1_BEFORE = join(OUT_DIR, 'v1-antes.json')
const THEME_LABEL = { light: 'Claro', dark: 'Escuro', system: 'Sistema' }
const GROUP_JS = `document.querySelector('[role="group"][aria-label="Tema"]')`
const RAIL_SETTINGS_JS = `document.querySelector('button[aria-label="Configurações"]')`
const STORE_JS = STORE('team')
// Esquema da migração v1 (51A), literal: o banco-v1 precisa ser o que a 51A criava, não o que a 6B cria.
const V1_SCHEMA = `
  CREATE TABLE projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    selected INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
  );
  CREATE UNIQUE INDEX projects_one_selected ON projects(selected) WHERE selected = 1;
  CREATE TABLE messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects(id),
    from_agent TEXT NOT NULL,
    to_agent TEXT NOT NULL,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL
  );
  CREATE INDEX messages_by_project ON messages(project_id, id);
  CREATE TABLE schema_version (version INTEGER NOT NULL);
  INSERT INTO schema_version(version) VALUES (1);`
const V1_MESSAGES = [
  { from: 'user', to: 'ember', text: 'pedido antigo da 51A' },
  { from: 'ember', to: 'user', text: 'resposta antiga da 51A' },
]

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-configuracoes.md',
  title: 'Etapa 6B · Configurações no SQLite',
  scriptName: 'configuracoes.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/configuracoes-rodar.sh',
})
const { dbPath, check, resetDataDir, restoreDirAcl, readDb } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement } = cdp

const settingsRows = () => readDb('SELECT key, value FROM settings ORDER BY key')
const schemaVersions = () => readDb('SELECT version FROM schema_version')
const themeAttr = () => evaluate(`document.documentElement.getAttribute('data-theme')`)
const feedErrors = () => evaluate(`${STORE_JS}.feed.filter((e) => e.type === 'error').map((e) => e.message)`)
const pressedLabels = () =>
  evaluate(`[...${GROUP_JS}.querySelectorAll('button')].filter((b) => b.getAttribute('aria-pressed') === 'true').map((b) => b.textContent.trim())`)
const alertText = () => evaluate(`${GROUP_JS}?.parentElement.querySelector('[role="alert"]')?.textContent ?? null`)

async function waitUntil(expressionJs, description) {
  const deadline = Date.now() + WAIT_TIMEOUT_MS
  while (Date.now() < deadline) {
    if (await evaluate(expressionJs)) return
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

async function openSettingsPage() {
  await waitUntil(`Boolean(${RAIL_SETTINGS_JS})`, 'botão Configurações no trilho')
  await clickElement(RAIL_SETTINGS_JS)
  await waitUntil(`Boolean(${GROUP_JS})`, 'seletor de tema na página Configurações')
}

async function chooseTheme(theme) {
  await clickElement(`[...${GROUP_JS}.querySelectorAll('button')].find((b) => b.textContent.trim() === '${THEME_LABEL[theme]}')`)
  await sleep(SETTLE_MS * 2)
}

// Recarrega a página com um observador instalado antes do primeiro script: registra cada valor de data-theme
// e o tema no instante em que o #app ganha o primeiro filho (a tela monta).
const FIRST_FRAME_HOOK = `
  window.__themeLog = []
  window.__themeAtMount = undefined
  new MutationObserver(() => {
    const root = document.documentElement
    if (!root) return
    const theme = root.getAttribute('data-theme')
    const last = window.__themeLog.at(-1)
    if (last === undefined ? theme !== null : last !== theme) window.__themeLog.push(theme)
    const app = document.querySelector('#app')
    if (window.__themeAtMount === undefined && app && app.childElementCount > 0) window.__themeAtMount = theme
  }).observe(document, { attributes: true, attributeFilter: ['data-theme'], childList: true, subtree: true })`

async function reloadWithFirstFrameHook() {
  await send('Page.enable')
  await send('Page.addScriptToEvaluateOnNewDocument', { source: FIRST_FRAME_HOOK })
  await send('Page.reload')
  await sleep(SETTLE_MS * 3)
  await waitUntil(`window.__themeAtMount !== undefined && Boolean(${STORE_JS})`, 'app remontado após reload')
  return evaluate('({ log: window.__themeLog, atMount: window.__themeAtMount })')
}

async function checkReopenedWith(theme) {
  const { log, atMount } = await reloadWithFirstFrameHook()
  check(`abre ${theme} desde o primeiro quadro: data-theme já é "${theme}" quando a tela monta`, atMount === theme, { atMount })
  check(`nunca passou por outro tema antes (log do atributo: só "${theme}")`, sameJson(log, [theme]), log)
  await openSettingsPage()
  const pressed = await pressedLabels()
  check(`o seletor da página Configurações reflete o tema carregado (${THEME_LABEL[theme]})`, sameJson(pressed, [THEME_LABEL[theme]]), pressed)
}

const PRE = {
  fresh: resetDataDir,
  'reabrir-escuro': () => {},
  'reabrir-claro': () => {},
  'reabrir-sistema': () => {},
  'banco-v1': () => {
    resetDataDir()
    const db = new DatabaseSync(dbPath)
    try {
      db.exec(V1_SCHEMA)
      db.exec("INSERT INTO projects(name, path, selected) VALUES ('Projeto padrão', '', 1), ('Antigo', 'C:\\antigo', 0)")
      const insert = db.prepare('INSERT INTO messages(project_id, from_agent, to_agent, text, created_at) VALUES (1, ?, ?, ?, ?)')
      V1_MESSAGES.forEach((message, index) => insert.run(message.from, message.to, message.text, 1700000000000 + index))
      const projects = db.prepare('SELECT id, name, path, selected, created_at FROM projects ORDER BY id').all().map((row) => ({ ...row }))
      const messages = db.prepare('SELECT id, project_id, from_agent, to_agent, text, created_at FROM messages ORDER BY id').all().map((row) => ({ ...row }))
      writeFileSync(V1_BEFORE, JSON.stringify({ projects, messages }))
    } finally {
      db.close()
    }
  },
  'valor-invalido': () => {
    resetDataDir()
    copyFileSync(BACKUP_DB, dbPath)
    const db = new DatabaseSync(dbPath)
    try {
      db.exec("DELETE FROM settings; INSERT INTO settings(key, value) VALUES ('theme', 'roxo'), ('outra', 'x')")
    } finally {
      db.close()
    }
  },
  corrompido: () => {
    resetDataDir()
    writeFileSync(dbPath, CORRUPT_CONTENT)
    writeFileSync(join(OUT_DIR, 'corrompido.sha256'), sha256(dbPath))
  },
  'somente-leitura': () => {
    resetDataDir()
    copyFileSync(BACKUP_DB, dbPath)
    writeFileSync(join(OUT_DIR, 'somente-leitura.sha256'), sha256(dbPath))
    spawnSync('attrib', ['+R', dbPath])
  },
  'invoke-direto': resetDataDir,
}

const RUN = {
  async fresh() {
    check('primeira abertura: sem data-theme (Sistema)', (await themeAttr()) === null, await themeAttr())
    const initial = await invoke('get_settings')
    check('primeira abertura: get_settings devolve {} (sem a chave theme)', sameJson(initial.ok, {}), initial)
    await openSettingsPage()
    check('primeira abertura: seletor mostra Sistema', sameJson(await pressedLabels(), ['Sistema']), await pressedLabels())
    await chooseTheme('dark')
    check('clicar Escuro aplica data-theme="dark" na hora', (await themeAttr()) === 'dark', await themeAttr())
    check('sem alerta de erro ao salvar', (await alertText()) === null, await alertText())
    const saved = await invoke('get_settings')
    check('get_settings devolve {theme:"dark"} depois do clique', sameJson(saved.ok, { [THEME_KEY]: 'dark' }), saved)
  },
  async 'reabrir-escuro'() {
    await checkReopenedWith('dark')
    await chooseTheme('light')
    check('clicar Claro aplica data-theme="light"', (await themeAttr()) === 'light', await themeAttr())
  },
  async 'reabrir-claro'() {
    await checkReopenedWith('light')
    await chooseTheme('system')
    check('clicar Sistema remove data-theme', (await themeAttr()) === null, await themeAttr())
    check('Sistema fica persistido: get_settings devolve {theme:"system"}', sameJson((await invoke('get_settings')).ok, { [THEME_KEY]: 'system' }))
  },
  async 'reabrir-sistema'() {
    const { log, atMount } = await reloadWithFirstFrameHook()
    check('Sistema persistido: abre sem data-theme (log vazio e nada na montagem)', sameJson(log, []) && atMount === null, { log, atMount })
    await openSettingsPage()
    check('o seletor da página Configurações reflete Sistema', sameJson(await pressedLabels(), ['Sistema']), await pressedLabels())
    check('get_settings segue {theme:"system"}', sameJson((await invoke('get_settings')).ok, { [THEME_KEY]: 'system' }))
  },
  async 'banco-v1'() {
    const before = JSON.parse(readFileSync(V1_BEFORE, 'utf8'))
    check('banco v1 abre sem problema (db_problem null)', (await invoke('db_problem')).ok === null)
    const projects = (await invoke('list_projects')).ok
    check('projetos do banco v1 intactos (mesmos ids, nomes e seleção)', sameJson(projects.map((p) => [p.id, p.name, p.path, p.selected]), before.projects.map((p) => [p.id, p.name, p.path, p.selected === 1])), projects)
    const history = (await invoke('load_history', { projectId: 1 })).ok
    check('histórico do banco v1 carrega', sameJson(history.map((m) => ({ from: m.from, to: m.to, text: m.text })), V1_MESSAGES), history)
    const feed = await evaluate(`${STORE_JS}.feed.map((e) => ({ from: e.from, to: e.to, text: e.text }))`)
    check('o feed da tela mostra o histórico do banco v1', sameJson(feed, V1_MESSAGES), feed)
    check('banco v1 migrado sem tema salvo: get_settings {} e sem data-theme', sameJson((await invoke('get_settings')).ok, {}) && (await themeAttr()) === null)
  },
  async 'valor-invalido'() {
    check('theme="roxo" no banco: abre em Sistema (sem data-theme)', (await themeAttr()) === null, await themeAttr())
    check('get_settings descarta as linhas inválidas (theme=roxo e chave desconhecida)', sameJson((await invoke('get_settings')).ok, {}))
    check('sem erro no feed', sameJson(await feedErrors(), []), await feedErrors())
    await openSettingsPage()
    check('seletor mostra Sistema e não há alerta de erro na tela', sameJson(await pressedLabels(), ['Sistema']) && (await alertText()) === null, { pressed: await pressedLabels(), alert: await alertText() })
  },
  async corrompido() {
    await degradedChecks(/corrompido/, '"corrompido…"')
  },
  async 'somente-leitura'() {
    await degradedChecks(/^Sem acesso ao banco de dados/, '"Sem acesso…"')
  },
  async 'invoke-direto'() {
    const rejects = async (name, key, value) => {
      const result = await invoke('set_setting', { key, value })
      check(name, result.err === `A configuração ${key} não aceita o valor ${JSON.stringify(value)}.`, result)
    }
    await rejects('set_setting("theme","roxo") rejeita com a mensagem exata', THEME_KEY, 'roxo')
    await rejects('set_setting("x","dark") (chave desconhecida) rejeita', 'x', 'dark')
    await rejects('set_setting("theme","") (valor vazio) rejeita', THEME_KEY, '')
    await rejects('set_setting("","dark") (chave vazia) rejeita', '', 'dark')
    await rejects('set_setting("theme","DARK") (caixa diferente) rejeita', THEME_KEY, 'DARK')
    const injection = await invoke('set_setting', { key: THEME_KEY, value: "dark'; DROP TABLE settings;--" })
    check('valor com SQL é rejeitado pela allowlist', typeof injection.err === 'string' && injection.err.includes('não aceita o valor'), injection)
    check('nada foi gravado pelas rejeições: get_settings {}', sameJson((await invoke('get_settings')).ok, {}))
    const valid = await invoke('set_setting', { key: THEME_KEY, value: 'light' })
    check('set_setting("theme","light") é aceito', valid.err === undefined, valid)
    check('get_settings devolve {theme:"light"}', sameJson((await invoke('get_settings')).ok, { [THEME_KEY]: 'light' }))
  },
}

// Banco degradado (critério 5): o app abre, o feed mostra o problema da 51A, o tema troca na sessão e avisa que não salvou.
async function degradedChecks(reasonPattern, reasonName) {
  const problem = (await invoke('db_problem')).ok
  check(`db_problem traz o motivo ${reasonName}`, reasonPattern.test(problem?.reason ?? ''), problem)
  check('o feed mostra o problema do banco e nada além', sameJson(await feedErrors(), [problem?.reason]), await feedErrors())
  check('abre em Sistema (sem data-theme)', (await themeAttr()) === null, await themeAttr())
  check('get_settings rejeita com o mesmo motivo (modo degradado)', (await invoke('get_settings')).err === problem?.reason)
  await openSettingsPage()
  await chooseTheme('dark')
  check('trocar para Escuro funciona na sessão (data-theme="dark")', (await themeAttr()) === 'dark', await themeAttr())
  const alert = await alertText()
  check(`aparece o alerta "${SAVE_ERROR_PREFIX}: …" com o motivo`, alert?.startsWith(`${SAVE_ERROR_PREFIX}: `) && alert.includes(problem?.reason), alert)
  await chooseTheme('light')
  check('trocar de novo para Claro continua funcionando (app não travou)', (await themeAttr()) === 'light' && (await alertText()) !== null, await themeAttr())
}

const POST = {
  fresh() {
    check('banco: schema_version [1,2] (duas linhas)', sameJson(schemaVersions(), SCHEMA_VERSIONS), schemaVersions())
    check('banco: settings tem só theme=dark', sameJson(settingsRows(), [{ key: THEME_KEY, value: 'dark' }]), settingsRows())
    mkdirSync(OUT_DIR, { recursive: true })
    copyFileSync(dbPath, BACKUP_DB)
  },
  'reabrir-escuro'() {
    check('banco: theme=light e schema_version [1,2]', sameJson(settingsRows(), [{ key: THEME_KEY, value: 'light' }]) && sameJson(schemaVersions(), SCHEMA_VERSIONS), settingsRows())
  },
  'reabrir-claro'() {
    check('banco: theme=system', sameJson(settingsRows(), [{ key: THEME_KEY, value: 'system' }]), settingsRows())
  },
  'reabrir-sistema'() {
    check('banco após 3 reaberturas: migração não reaplicada (schema_version [1,2]) e theme=system', sameJson(schemaVersions(), SCHEMA_VERSIONS) && sameJson(settingsRows(), [{ key: THEME_KEY, value: 'system' }]))
  },
  'banco-v1'() {
    const before = JSON.parse(readFileSync(V1_BEFORE, 'utf8'))
    check('banco v1 migrado: schema_version [1,2]', sameJson(schemaVersions(), SCHEMA_VERSIONS), schemaVersions())
    check('projetos preservados linha a linha (inclusive created_at)', sameJson(readDb('SELECT id, name, path, selected, created_at FROM projects ORDER BY id'), before.projects))
    check('mensagens preservadas linha a linha', sameJson(readDb('SELECT id, project_id, from_agent, to_agent, text, created_at FROM messages ORDER BY id'), before.messages))
    check('tabela settings criada e vazia', sameJson(settingsRows(), []), settingsRows())
  },
  'valor-invalido'() {
    check('linhas inválidas seguem como estavam (theme=roxo e outra=x, sem alteração)', sameJson(settingsRows(), [{ key: 'outra', value: 'x' }, { key: THEME_KEY, value: 'roxo' }]), settingsRows())
  },
  corrompido() {
    check('arquivo corrompido não foi alterado (mesmo SHA-256)', sha256(dbPath) === readFileSync(join(OUT_DIR, 'corrompido.sha256'), 'utf8'))
    check('nenhum arquivo extra no diretório de dados', sameJson(readdirSync(DATA_DIR), [DB_FILE]))
  },
  'somente-leitura'() {
    restoreDirAcl()
    check('banco somente leitura não foi alterado (mesmo SHA-256)', sha256(dbPath) === readFileSync(join(OUT_DIR, 'somente-leitura.sha256'), 'utf8'))
    check('settings do banco somente leitura seguem theme=dark (nada gravado)', sameJson(settingsRows(), [{ key: THEME_KEY, value: 'dark' }]), settingsRows())
  },
  'invoke-direto'() {
    check('banco: settings só tem theme=light e a tabela segue íntegra', sameJson(settingsRows(), [{ key: THEME_KEY, value: 'light' }]), settingsRows())
  },
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return restoreDirAcl()
  const step = { pre: PRE, post: POST, run: RUN }[MODE]?.[PHASE]
  if (step === undefined) throw new Error(`modo/fase desconhecidos: ${MODE} ${PHASE}`)
  if (MODE !== 'run') return step()
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await step()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
