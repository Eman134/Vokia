// E2E da Etapa 51A (persistência SQLite). Uso (via persistencia-rodar.sh): node e2e/persistencia.cdp.mjs <pre|run|post> <fase>
// pre/post mexem no diretório de dados com o app fechado; run fala com o app aberto por CDP.
import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { DB_FILE, createKit, sameJson, sha256 } from './apoio-fases.mjs'
// Gravado pelo registro de agentes (481cb90, src-tauri/src/agents.rs) junto do banco.
const AGENTS_FILE = 'agents.json'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-persistencia'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e51a'
const POLL_MS = 250
const SETTLE_MS = 300
const QUIET_MS = 1500
const REQUEST_TIMEOUT_MS = 60000
const RESEND_AFTER_MS = 6000
const FAKE_DELAY_MS = 400
const HISTORY_LIMIT = 500
// Uma linha por entrada de MIGRATIONS em src-tauri/src/db.rs.
const MIGRATION_COUNT = 11
const SCHEMA_VERSIONS = Array.from({ length: MIGRATION_COUNT }, (_, index) => ({ version: index + 1 }))
const BULK_MESSAGES = 600
// O projeto padrão foi removido em 2635261: o primeiro projeto criado é o de base.
const BASE_PROJECT_ID = 1
const SECOND_PROJECT_ID = 2
const PLAIN_PROJECT_ID = 3
const SECOND_PROJECT_DIR_NAME = 'segundo projeto'
const SECOND_PROJECT_ICON = 'folder'
const DELEGATION_REQUEST = '@ember peça ao vexa um resumo'
const SPECIAL_REQUEST = `@ember oi "aspas" 'simples'; DROP TABLE messages;-- 100% a_b \\ 🙂 ação`
const PLAIN_REPLY = 'Oi! Em que posso ajudar?'
const CORRUPT_CONTENT = 'isto não é um banco SQLite, é texto qualquer. '.repeat(40)
const STORE_JS = STORE('team')
const INPUT_SELECTOR = 'form input[role="combobox"]'
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-persistencia.md',
  title: 'Etapa 51A · Persistência SQLite (base, projeto e histórico)',
  scriptName: 'persistencia.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/persistencia-rodar.sh',
})
const { dbPath: DB_PATH, check, resetDataDir, denyDirWrite, restoreDirAcl, readDb } = kit
const FEED_FILE = (name) => join(OUT_DIR, `feed-${name}.json`)

const messageRows = () => readDb('SELECT id, project_id, from_agent, to_agent, text, created_at FROM messages ORDER BY id')
const pickMessage = (entry) => ({ from: entry.from, to: entry.to, text: entry.text })
const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message').map(pickMessage)
const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)
const readFeedFile = (name) => JSON.parse(readFileSync(FEED_FILE(name), 'utf8'))
const writeFeedFile = (name, value) => writeFileSync(FEED_FILE(name), JSON.stringify(value, null, 1))

// ---------- CDP ----------
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const snapshot = () =>
  evaluate(`(() => {
    const team = ${STORE_JS}
    const input = ${INPUT_EL}
    return { feed: team.feed.map((e) => ({ ...e })), states: { ...team.states }, inputDisabled: input ? input.disabled : null }
  })()`)

async function pressEnter() {
  const common = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text: '\r' })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

async function waitFor(predicate, description, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  let snap = null
  while (Date.now() < deadline) {
    snap = await snapshot()
    if (predicate(snap)) return snap
    await sleep(POLL_MS)
  }
  // Diagnóstico do ponto de parada: estados e as últimas entradas do feed.
  const tail = snap?.feed.slice(-4).map((e) => `${e.type}:${e.from ?? ''}>${e.to ?? ''}:${(e.text ?? e.message ?? '').slice(0, 60)}`)
  throw new Error(`tempo esgotado: ${description} | estados=${JSON.stringify(snap?.states)} | feed=${JSON.stringify(tail)}`)
}

// Menção inline no campo (Etapa 13): o destinatário vem do texto, sem estado pegajoso para limpar.
const answered = (snap, before) => snap.feed.length > before + 1
const failed = (snap, before) => errorsOf(snap.feed.slice(before)).length > 0

async function submit(text, done = answered) {
  const before = (await snapshot()).feed.length
  await clickElement(INPUT_EL)
  await evaluate(`${INPUT_EL}.focus(); ${INPUT_EL}.select()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
  await pressEnter()
  const sent = (snap) => snap.feed.length > before
  try {
    await waitFor(sent, 'mensagem do usuário no feed', RESEND_AFTER_MS)
  } catch {
    // O primeiro Enter pode cair antes de o campo assentar o texto inserido (mesmo contorno do E2E de delegação).
    await pressEnter()
    await waitFor(sent, 'mensagem do usuário no feed (após reenviar Enter)', REQUEST_TIMEOUT_MS)
  }
  let lastLength = -1
  let quietSince = Date.now()
  const end = await waitFor((snap) => {
    if (snap.feed.length !== lastLength) {
      lastLength = snap.feed.length
      quietSince = Date.now()
    }
    return Object.values(snap.states).every((state) => state === 'idle') && done(snap, before) && Date.now() - quietSince >= QUIET_MS
  }, `"${text}" até o fim`, REQUEST_TIMEOUT_MS)
  return { feed: end.feed.slice(before), all: end.feed }
}

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

const delegationScript = { delayMs: FAKE_DELAY_MS, script: ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.'] }
const DELEGATION_MESSAGES = [
  { from: 'user', to: 'ember', text: DELEGATION_REQUEST },
  { from: 'ember', to: 'vexa', text: 'Vou pedir ao Vexa.' },
  { from: 'ember', to: 'vexa', text: 'Resuma o trabalho em uma frase.' },
  { from: 'vexa', to: 'ember', text: 'Feito: tudo pronto.' },
  { from: 'ember', to: 'user', text: 'Vexa terminou: tudo pronto.' },
]
const SPECIAL_MESSAGES = [
  { from: 'user', to: 'ember', text: SPECIAL_REQUEST },
  { from: 'ember', to: 'user', text: PLAIN_REPLY },
]

const selectedOf = (projects) => projects.filter((project) => project.selected)

// ---------- fases: pre (app fechado) ----------
const PRE = {
  fresh: resetDataDir,
  reabrir1: () => {},
  reabrir2: () => {},
  vazio: () => {
    resetDataDir()
    writeFileSync(DB_PATH, '')
  },
  corrompido: () => {
    resetDataDir()
    writeFileSync(DB_PATH, CORRUPT_CONTENT)
    writeFileSync(join(OUT_DIR, 'corrompido.sha256'), sha256(DB_PATH))
  },
  'arquivo-somente-leitura': () => {
    resetDataDir()
    copyFileSync(join(OUT_DIR, 'banco-fresh-backup.db'), DB_PATH)
    writeFileSync(join(OUT_DIR, 'somente-leitura.sha256'), sha256(DB_PATH))
    spawnSync('attrib', ['+R', DB_PATH])
  },
  'pasta-sem-permissao': () => {
    resetDataDir()
    denyDirWrite()
  },
  limite: () => {
    // Setup direto no banco (app fechado): o produto não tem comando para gravar em lote.
    const db = new DatabaseSync(DB_PATH)
    try {
      db.exec(`UPDATE projects SET selected = 0; UPDATE projects SET selected = 1 WHERE id = ${BASE_PROJECT_ID}`)
      const insert = db.prepare(`INSERT INTO messages(project_id, from_agent, to_agent, text, created_at) VALUES (${BASE_PROJECT_ID}, 'user', 'ember', ?, ?)`)
      const sameMillisecond = 1700000000000
      for (let index = 0; index < BULK_MESSAGES; index += 1) {
        insert.run(`lote-${index}`, sameMillisecond)
      }
    } finally {
      db.close()
    }
  },
}

// ---------- fases: run (app aberto) ----------
const RUN = {
  async fresh() {
    const problem = await invoke('db_problem')
    check('primeira execução: db_problem é null', problem.ok === null, problem)
    check('primeira execução: vokia.db criado no diretório de dados do identificador de teste', existsSync(DB_PATH), DB_PATH)
    const projects = (await invoke('list_projects')).ok
    check(
      'primeira execução: nenhum projeto (o projeto padrão deixou de existir)',
      projects?.length === 0,
      projects,
    )
    const initial = await snapshot()
    check('primeira execução: feed começa vazio e sem erro', initial.feed.length === 0, initial.feed)

    const base = await selectBaseProject(evaluate)
    check('projeto de base com pasta criado como 1º projeto e selecionado antes dos pedidos', base.id === BASE_PROJECT_ID && base.path !== '' && selectedOf((await invoke('list_projects')).ok).map((project) => project.id).join() === String(BASE_PROJECT_ID), base)

    resetFake(delegationScript)
    const delegation = await submit(DELEGATION_REQUEST)
    check('feed ao vivo: usuário, Ember→Vexa (texto e pedido), Vexa→Ember, Ember→usuário', sameJson(messagesOf(delegation.feed), DELEGATION_MESSAGES), messagesOf(delegation.feed))
    resetFake({})
    const special = await submit(SPECIAL_REQUEST)
    check('feed ao vivo: pedido com aspas, SQL, %, _, barra, emoji e acento mais a resposta', sameJson(messagesOf(special.feed), SPECIAL_MESSAGES), messagesOf(special.feed))

    const live = messagesOf(special.all)
    writeFeedFile('fresh', live)
    const history = (await invoke('load_history', { projectId: BASE_PROJECT_ID })).ok
    check('load_history logo após o fluxo devolve o mesmo feed, na mesma ordem', sameJson(history.map(pickMessage), live), history.map(pickMessage))
    check('load_history só devolve eventos do tipo message', history.every((event) => event.type === 'message'), history.map((event) => event.type))
  },

  async reabrir1() {
    const expected = readFeedFile('fresh')
    const snap = await snapshot()
    check('reabrir 1: feed idêntico ao de antes de fechar (ordem, remetente, destinatário, texto, incluindo delegação)', sameJson(messagesOf(snap.feed), expected), messagesOf(snap.feed))
    check('reabrir 1: nenhuma entrada de erro no feed', errorsOf(snap.feed).length === 0, errorsOf(snap.feed))
    check('reabrir 1: feed sem mensagem duplicada (mesmo tamanho)', snap.feed.length === expected.length, snap.feed.length)
    const projects = (await invoke('list_projects')).ok
    check('reabrir 1: continua só o projeto de base, selecionado (não duplicou)', projects.length === 1 && sameJson(selectedOf(projects).map((project) => project.id), [BASE_PROJECT_ID]), projects)

    await evaluate(`${STORE_JS}.recheckCli()`)
    await sleep(SETTLE_MS * 2)
    const rechecked = await snapshot()
    check('recheckCli recarrega o histórico sem duplicar mensagens', sameJson(messagesOf(rechecked.feed), expected), messagesOf(rechecked.feed).length)

    // Comandos de projeto (critérios 4 e 5)
    const selectMissing = await invoke('select_project', { id: 9999 })
    check('select_project(9999): erro "O projeto 9999 não existe."', selectMissing.err === 'O projeto 9999 não existe.', selectMissing)
    const afterMissing = (await invoke('list_projects')).ok
    check('select_project inexistente não altera a seleção (transação desfeita): o de base segue selecionado', sameJson(selectedOf(afterMissing).map((project) => project.id), [BASE_PROJECT_ID]), afterMissing)
    const fixtures = mkdtempSync(join(tmpdir(), 'vokia-e2e51a-'))
    const secondPath = join(fixtures, SECOND_PROJECT_DIR_NAME)
    mkdirSync(secondPath)
    const folderInput = (name, path, symbol = SECOND_PROJECT_ICON) => ({ input: { name, symbol, description: '', origin: { kind: 'folder', path } } })
    const emptyName = await invoke('create_project', folderInput('  ', secondPath))
    check('create_project com nome vazio: "O nome do projeto não pode ser vazio."', emptyName.err?.code === 'Db' && emptyName.err.message === 'O nome do projeto não pode ser vazio.', emptyName)
    const emptyPath = await invoke('create_project', folderInput('Segundo', '   '))
    check('create_project com pasta vazia: FolderNotFound "Informe o caminho completo da pasta."', emptyPath.err?.code === 'FolderNotFound' && emptyPath.err.message === 'Informe o caminho completo da pasta.', emptyPath)
    const second = await invoke('create_project', folderInput('Segundo', secondPath))
    check('create_project válido devolve o projeto novo, não selecionado, com símbolo e origem pasta', second.ok?.id === SECOND_PROJECT_ID && second.ok.name === 'Segundo' && second.ok.path === secondPath && second.ok.selected === false && second.ok.symbol === SECOND_PROJECT_ICON && second.ok.originKind === 'folder' && second.ok.originRepo === null, second)
    const duplicate = await invoke('create_project', folderInput('Outro', secondPath))
    check('create_project com pasta repetida: ProjectAlreadyAdded "Já existe um projeto na pasta …"', duplicate.err?.code === 'ProjectAlreadyAdded' && duplicate.err.message === `Já existe um projeto na pasta ${secondPath}.`, duplicate)
    const plainPath = join(fixtures, 'pasta-comum')
    mkdirSync(plainPath)
    const plain = await invoke('create_project', folderInput('Pasta comum', plainPath))
    check('create_project em pasta comum sem git: aceito, id 3, não selecionado, e o total passa a 3', plain.ok?.id === PLAIN_PROJECT_ID && plain.ok.selected === false && (await invoke('list_projects')).ok.length === 3, plain)
    const selectSecond = await invoke('select_project', { id: SECOND_PROJECT_ID })
    const afterSelect = (await invoke('list_projects')).ok
    check('select_project(2): exatamente um selecionado e é o 2', selectSecond.err === undefined && sameJson(selectedOf(afterSelect).map((project) => project.id), [SECOND_PROJECT_ID]), afterSelect)

    // O front envia o projeto da store `projects` em cada pedido: depois de select_project por invoke, recarrega a store (como em cdp-comum.mjs).
    await evaluate(`${STORE('projects')}.load()`)
    resetFake({})
    await submit('@ember oi')
    const second2 = (await invoke('load_history', { projectId: SECOND_PROJECT_ID })).ok.map(pickMessage)
    const first = (await invoke('load_history', { projectId: BASE_PROJECT_ID })).ok.map(pickMessage)
    check('mensagens novas após select_project vão só para o projeto novo', sameJson(second2, [{ from: 'user', to: 'ember', text: '@ember oi' }, { from: 'ember', to: 'user', text: PLAIN_REPLY }]), second2)
    check('load_history do projeto de base não recebeu as mensagens novas', sameJson(first, expected), first)
    writeFeedFile('projeto2', second2)
    // Limpeza da pasta temporária: o app pode ainda segurar a pasta do projeto (EPERM no Windows). Não é checagem.
    try {
      rmSync(fixtures, { recursive: true, force: true })
    } catch (error) {
      console.log(`AVISO | limpeza de ${fixtures} não concluída: ${error.code}`)
    }
  },

  async reabrir2() {
    const snap = await snapshot()
    check('reabrir 2: o feed é o do projeto selecionado (2), não o do projeto de base', sameJson(messagesOf(snap.feed), readFeedFile('projeto2')), messagesOf(snap.feed))
    const projects = (await invoke('list_projects')).ok
    check('reabrir 2: três projetos, o 2 selecionado, nenhum duplicado', projects.length === 3 && sameJson(selectedOf(projects).map((project) => project.id), [SECOND_PROJECT_ID]), projects)
    const first = (await invoke('load_history', { projectId: BASE_PROJECT_ID })).ok.map(pickMessage)
    check('reabrir 2: histórico do projeto de base intacto', sameJson(first, readFeedFile('fresh')), first.length)
    const missing = (await invoke('load_history', { projectId: 777 })).ok
    check('load_history de projeto inexistente devolve lista vazia', sameJson(missing, []), missing)
  },

  async limite() {
    const projects = (await invoke('list_projects')).ok
    const history = (await invoke('load_history', { projectId: BASE_PROJECT_ID })).ok.map(pickMessage)
    const lastBulk = history.at(-1)
    const bulkTexts = history.map((entry) => entry.text)
    check(`load_history devolve no máximo ${HISTORY_LIMIT} mensagens (projeto de base tem ${readFeedFile('fresh').length + BULK_MESSAGES})`, history.length === HISTORY_LIMIT, history.length)
    check('as 500 são as mais recentes: a última é lote-599 e a primeira lote-' + (BULK_MESSAGES - HISTORY_LIMIT), lastBulk?.text === `lote-${BULK_MESSAGES - 1}` && bulkTexts[0] === `lote-${BULK_MESSAGES - HISTORY_LIMIT}`, [bulkTexts[0], lastBulk?.text])
    check('ordem crescente de gravação mesmo com created_at igual em todas (mesmo milissegundo)', sameJson(bulkTexts, Array.from({ length: HISTORY_LIMIT }, (_, index) => `lote-${BULK_MESSAGES - HISTORY_LIMIT + index}`)), bulkTexts.slice(0, 3))
    check('projeto de base selecionado depois da preparação', sameJson(selectedOf(projects).map((project) => project.id), [BASE_PROJECT_ID]), projects)
    const snap = await snapshot()
    check('feed ao abrir mostra as mesmas 500', sameJson(messagesOf(snap.feed), history), snap.feed.length)
  },

  async vazio() {
    const problem = await invoke('db_problem')
    check('vokia.db de 0 bytes: tratado como banco novo (db_problem null)', problem.ok === null, problem)
    const projects = (await invoke('list_projects')).ok
    check('vokia.db de 0 bytes: banco novo sem nenhum projeto', projects?.length === 0, projects)
    const snap = await snapshot()
    check('vokia.db de 0 bytes: feed sem erro', errorsOf(snap.feed).length === 0, snap.feed)
  },

  async corrompido() {
    await degradedChecks({ reasonPattern: /corrompido/, reasonName: '"corrompido…"' })
  },

  async 'arquivo-somente-leitura'() {
    await degradedChecks({ reasonPattern: /^Sem acesso ao banco de dados/, reasonName: '"Sem acesso…"' })
  },

  async 'pasta-sem-permissao'() {
    await degradedChecks({ reasonPattern: /^Sem acesso ao banco de dados/, reasonName: '"Sem acesso…"' })
  },
}

// Modo degradado (critério 3): erro específico no feed, app utilizável em memória, nada gravado.
async function degradedChecks({ reasonPattern, reasonName }) {
  const problem = await invoke('db_problem')
  const reason = problem.ok?.reason ?? ''
  check(`db_problem traz o motivo específico ${reasonName}`, reasonPattern.test(reason), problem)
  check('motivo cita o caminho do vokia.db', reason.includes(DB_FILE), reason)
  const snap = await snapshot()
  check('o feed mostra exatamente uma entrada de erro, com o mesmo motivo, e nada mais', sameJson(errorsOf(snap.feed), [reason]) && snap.feed.length === 1, snap.feed)
  check('o app abre utilizável (campo de pedido habilitado, sem tela de erro)', snap.inputDisabled === false, snap.inputDisabled)
  const list = await invoke('list_projects')
  check('list_projects devolve o mesmo motivo (modo degradado)', list.err === reason, list)
  const history = await invoke('load_history', { projectId: 1 })
  check('load_history devolve o mesmo motivo (modo degradado)', history.err === reason, history)

  resetFake({})
  const after = await submit('@ember oi', failed)
  check('pedido recusado: o feed recebe só o erro com o mesmo motivo do banco indisponível', sameJson(after.feed.map((entry) => (entry.type === 'error' ? entry.message : entry.type)), [reason]), after.feed)
  check('pedido recusado: nenhuma mensagem do usuário nem resposta de agente no feed', messagesOf(after.all).length === 0, messagesOf(after.all))
  const settled = await snapshot()
  check('pedido recusado: agentes em idle e campo de pedido habilitado', Object.values(settled.states).every((state) => state === 'idle') && settled.inputDisabled === false, settled.states)
}

// ---------- fases: post (app fechado) ----------
const POST = {
  fresh() {
    const versions = readDb('SELECT version FROM schema_version')
    check('banco: schema_version tem uma linha por migração (1 a 11)', sameJson(versions, SCHEMA_VERSIONS), versions)
    const projects = readDb('SELECT id, name, path, selected FROM projects ORDER BY id')
    check('banco: só o projeto de base, com pasta e selecionado', sameJson(projects.map((project) => [project.id, project.selected, project.path === '']), [[BASE_PROJECT_ID, 1, false]]), projects)
    const rows = messageRows()
    const expected = readFeedFile('fresh')
    check(
      'banco: from_agent/to_agent/text gravados na ordem do feed, todos no projeto de base',
      sameJson(rows.map((row) => ({ from: row.from_agent, to: row.to_agent, text: row.text })), expected) && rows.every((row) => row.project_id === BASE_PROJECT_ID),
      rows,
    )
    check('banco: ids crescentes e created_at não decrescente', rows.every((row, index) => index === 0 || (row.id > rows[index - 1].id && row.created_at >= rows[index - 1].created_at)), rows.map((row) => [row.id, row.created_at]))
    copyFileSync(DB_PATH, join(OUT_DIR, 'banco-fresh-backup.db'))
  },
  reabrir1() {
    const versions = readDb('SELECT version FROM schema_version')
    check('banco após 1ª reabertura: migração não reaplicada (schema_version com uma linha por migração)', sameJson(versions, SCHEMA_VERSIONS), versions)
    const projects = readDb('SELECT id, selected FROM projects ORDER BY id')
    check('banco: projetos 1, 2 e 3, só o 2 selecionado', sameJson(projects, [{ id: BASE_PROJECT_ID, selected: 0 }, { id: SECOND_PROJECT_ID, selected: 1 }, { id: PLAIN_PROJECT_ID, selected: 0 }]), projects)
    const byProject = readDb('SELECT project_id, COUNT(*) AS total FROM messages GROUP BY project_id ORDER BY project_id')
    check('banco: 7 mensagens no projeto de base e 2 no projeto 2, sem duplicata do recheckCli', sameJson(byProject, [{ project_id: BASE_PROJECT_ID, total: 7 }, { project_id: SECOND_PROJECT_ID, total: 2 }]), byProject)
  },
  reabrir2() {
    const versions = readDb('SELECT version FROM schema_version')
    check('banco após 2ª reabertura: schema_version continua com uma linha por migração', sameJson(versions, SCHEMA_VERSIONS), versions)
    const total = readDb('SELECT COUNT(*) AS total FROM messages')[0].total
    check('banco: reabrir não grava nem duplica mensagens (9 no total)', total === 9, total)
  },
  limite() {
    const total = readDb(`SELECT COUNT(*) AS total FROM messages WHERE project_id = ${BASE_PROJECT_ID}`)[0].total
    check(`banco: projeto de base mantém as ${BULK_MESSAGES} mensagens de lote além das 7 (a leitura limita, não apaga)`, total === 7 + BULK_MESSAGES, total)
  },
  vazio() {
    const versions = readDb('SELECT version FROM schema_version')
    check('banco criado do arquivo vazio: schema_version com uma linha por migração', sameJson(versions, SCHEMA_VERSIONS), versions)
  },
  corrompido() {
    check('arquivo corrompido não foi alterado (mesmo SHA-256)', sha256(DB_PATH) === readFileSync(join(OUT_DIR, 'corrompido.sha256'), 'utf8'))
    const files = readdirSync(DATA_DIR)
    check('nenhum arquivo extra criado no diretório de dados', sameJson(files.sort(), [AGENTS_FILE, DB_FILE].sort()), files)
  },
  'arquivo-somente-leitura'() {
    restoreDirAcl()
    check('banco somente leitura não foi alterado (mesmo SHA-256)', sha256(DB_PATH) === readFileSync(join(OUT_DIR, 'somente-leitura.sha256'), 'utf8'))
    const total = readDb('SELECT COUNT(*) AS total FROM messages')[0].total
    check('banco somente leitura continua com as 7 mensagens do backup, sem gravação nova', total === 7, total)
  },
  'pasta-sem-permissao'() {
    restoreDirAcl()
    const files = readdirSync(DATA_DIR)
    check('pasta sem permissão: nenhum arquivo criado', files.length === 0, files)
  },
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return restoreDirAcl()
  const table = { pre: PRE, post: POST, run: RUN }[MODE]
  const step = table?.[PHASE]
  if (step === undefined) throw new Error(`modo/fase desconhecidos: ${MODE} ${PHASE}`)
  if (MODE !== 'run') return step()
  await cdp.connect()
  try {
    await waitForAppMount()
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
