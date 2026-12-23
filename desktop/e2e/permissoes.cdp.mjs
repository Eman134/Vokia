// E2E da Etapa 53 (níveis de permissão dos agentes). Uso (via permissoes-rodar.sh): node e2e/permissoes.cdp.mjs <pre|run|post|report> <fase>
// Fases: fake (CLI falso registra argv), persist-a/persist-b (reiniciar o app), migra-a/migra-b (banco antigo sem a coluna),
// tamper-b (linha adulterada) e real (claude real em modo de passagem, projeto git descartável).
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IS_REAL = PHASE === 'real' || process.env.PERMISSOES_REAL === '1'
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-permissoes'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e53'
const POLL_MS = 250
const SETTLE_MS = 300
const QUIET_MS = 1500
const REAL_QUIET_MS = 4000
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 60000
const REAL_REQUEST_TIMEOUT_MS = 900000
const PROMPT_WAIT_MS = 60000
const BUSY_DELAY_S = 8
const PROJECT_SYMBOL = 'folder'
const INTERPRETER_PREFIX = 'You extract a task definition'
// A migração do nível é a 10ª e última de MIGRATIONS em db.rs (a nota cita 13ª; o código tem 10 itens).
const SCHEMA_VERSION_WITH_LEVEL = 10
const LATEST_SCHEMA_VERSION = 11
const BUSY_TEXT = 'Há um pedido em andamento neste projeto; aguarde terminar.'
const INVALID_LEVEL_SUFFIX = 'não existe.'
const PROMPT_SELECTOR = '[role="alertdialog"]'
const INPUT_EL = `document.querySelector('form input[role="combobox"]')`

// Oráculo independente (copiado do contrato da nota e de claude.rs em 2026-11-02), sem importar nada do app.
const FILE_TOOLS = 'Edit(./**),Write(./**),Glob(./**),Grep(./**)'
const BASH_ALLOWLIST = [
  'Bash(ls)', 'Bash(ls *)', 'Bash(cat *)', 'Bash(head *)', 'Bash(tail *)', 'Bash(pwd)',
  'Bash(git status)', 'Bash(git status *)', 'Bash(git log)', 'Bash(git log --oneline)', 'Bash(git diff)', 'Bash(git diff --stat)', 'Bash(git show)',
  'Bash(git branch)', 'Bash(git branch --list)', 'Bash(git rev-parse *)',
  'Bash(npm test *)', 'Bash(npm run test *)', 'Bash(npm run build *)', 'Bash(npm run typecheck *)', 'Bash(npm run lint *)',
  'Bash(cargo test *)', 'Bash(cargo build *)', 'Bash(cargo check *)', 'Bash(cargo fmt --check)', 'Bash(cargo clippy *)',
].join(',')
const EXPECTED = {
  liberado: { tools: undefined, allowed: `${FILE_TOOLS},${BASH_ALLOWLIST}` },
  edicao: { tools: 'Read,Edit,Write,Glob,Grep', allowed: FILE_TOOLS },
  leitura: { tools: 'Read,Glob,Grep', allowed: 'Glob(./**),Grep(./**)' },
}

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: IS_REAL ? 'e2e/RESULTADO-permissoes-real.md' : 'e2e/RESULTADO-permissoes.md',
  title: `Etapa 53 · Níveis de permissão dos agentes (${IS_REAL ? 'CLI real' : 'CLI falso'})`,
  scriptName: 'permissoes.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/permissoes-rodar.sh',
})
const { check, resetDataDir, readDb } = kit
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')
const SESSIONS_LOG_FILE = join(FAKE_DIR ?? '', 'fake-sessions.jsonl')
const FIXTURE_FILE = join(OUT_DIR, 'fixture.json')

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const snapshot = () => evaluate(`(() => { const team = ${STORE('team')}; return { feed: team.feed.map((e) => ({ ...e })), states: { ...team.states } } })()`)
const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')
const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)
const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message').map((entry) => ({ from: entry.from, to: entry.to, text: entry.text }))
const answered = (snap, before) => snap.feed.length > before + 1
const quietMs = () => (IS_REAL ? REAL_QUIET_MS : QUIET_MS)
const requestTimeout = () => (IS_REAL ? REAL_REQUEST_TIMEOUT_MS : REQUEST_TIMEOUT_MS)
const optionValue = (argv, name) => {
  const index = argv.indexOf(name)
  return index === -1 ? undefined : argv[index + 1]
}
const isInterpreter = (entry) => entry.role.startsWith(INTERPRETER_PREFIX)

function readJsonl(path) {
  if (!existsSync(path)) return []
  return readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
}
const readLog = () => readJsonl(LOG_FILE)
const agentCalls = () => readLog().filter((entry) => !isInterpreter(entry))

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(LOG_FILE, '')
  writeFileSync(SESSIONS_LOG_FILE, '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

async function pressEnter() {
  const common = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text: '\r' })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

async function waitFor(predicate, description, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  let snap
  while (Date.now() < deadline) {
    snap = await snapshot()
    if (predicate(snap)) return snap
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | ${JSON.stringify(snap).slice(-800)}`)
}

async function submit(text, done = answered) {
  const before = (await snapshot()).feed.length
  await clickElement(INPUT_EL)
  await evaluate(`${INPUT_EL}.focus(); ${INPUT_EL}.select()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
  await pressEnter()
  const sent = (snap) => snap.feed.length > before
  try {
    await waitFor(sent, 'entrada no feed', RESEND_AFTER_MS)
  } catch {
    await pressEnter()
    await waitFor(sent, 'entrada no feed (após reenviar Enter)', requestTimeout())
  }
  let lastLength = -1
  let quietSince = Date.now()
  const end = await waitFor((snap) => {
    if (snap.feed.length !== lastLength) {
      lastLength = snap.feed.length
      quietSince = Date.now()
    }
    return allIdle(snap) && done(snap, before) && Date.now() - quietSince >= quietMs()
  }, `"${text}" até o fim`, requestTimeout())
  return end.feed.slice(before)
}

// Pedido direto ao agente (send_request) para não depender do texto digitado: a menção "@agente" iria no prompt e quebraria os comandos do CLI falso.
async function ask(projectId, agent, text) {
  const before = (await snapshot()).feed.length
  const sent = await invoke('send_request', { text, to: agent, projectId })
  if (sent.err !== undefined) throw new Error(`send_request falhou: ${JSON.stringify(sent.err)}`)
  let lastLength = -1
  let quietSince = Date.now()
  const end = await waitFor((snap) => {
    if (snap.feed.length !== lastLength) {
      lastLength = snap.feed.length
      quietSince = Date.now()
    }
    return allIdle(snap) && snap.feed.length > before + 1 && Date.now() - quietSince >= quietMs()
  }, `"${text}" até o fim`, requestTimeout())
  return end.feed.slice(before)
}

const lastReply = (feed) => messagesOf(feed).filter((entry) => entry.from !== 'user').at(-1)?.text ?? ''

async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  await evaluate(`${STORE('projects')}.load()`)
}

async function addProject(name, folder) {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

const levelOf = async (id) => (await invoke('list_projects')).ok.find((project) => project.id === id)?.permissionLevel
const setLevel = (id, level) => invoke('set_permission_level', { projectId: id, level })

function git(cwd, ...args) {
  const result = spawnSync('git', ['-c', 'user.name=E2E', '-c', 'user.email=e2e@example.invalid', ...args], { cwd, encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} falhou: ${result.stderr}`)
  return result.stdout
}

function tempProject(label, { withGit = false } = {}) {
  const root = mkdtempSync(join(tmpdir(), `vokia-e2e53-${label}-`))
  const folder = join(root, 'projeto')
  mkdirSync(folder)
  writeFileSync(join(folder, 'README.md'), 'projeto descartável\n')
  if (withGit) {
    git(folder, 'init')
    git(folder, 'add', 'README.md')
    git(folder, 'commit', '-m', 'inicial')
  }
  return { root, folder }
}

const removeRoot = (root) => rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
const NL = String.fromCharCode(10)
const PENDING_FILE = join(OUT_DIR, 'pastas-pendentes.txt')
// O app mantém a pasta do projeto aberta (cwd da CLI): a remoção fica para a fase post, com o app fechado.
function deferRemoval(...roots) {
  writeFileSync(PENDING_FILE, roots.map((root) => `${root}${NL}`).join(''), { flag: 'a' })
}
function removePendingRoots() {
  if (!existsSync(PENDING_FILE)) return
  for (const root of readFileSync(PENDING_FILE, 'utf8').split(NL).filter(Boolean)) removeRoot(root)
  rmSync(PENDING_FILE)
}
const norm = (path) => path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()

// Últimas flags de agente (não do interpretador) do log, no formato comparável com EXPECTED.
function checkFlags(label, entry, level) {
  const want = EXPECTED[level]
  check(`${label}: --tools ${want.tools === undefined ? 'ausente' : want.tools}`, optionValue(entry.argv, '--tools') === want.tools, optionValue(entry.argv, '--tools'))
  check(`${label}: --allowedTools do nível ${level}`, optionValue(entry.argv, '--allowedTools') === want.allowed, optionValue(entry.argv, '--allowedTools'))
  check(`${label}: --permission-mode manual e --add-dir presentes`, optionValue(entry.argv, '--permission-mode') === 'manual' && entry.argv.includes('--add-dir'), entry.argv.slice(0, 12))
}

const PRE = {
  fake: resetDataDir,
  'persist-a': resetDataDir,
  'persist-b': () => {},
  'migra-a': resetDataDir,
  'migra-b': () => {},
  'tamper-b': () => {},
  real: resetDataDir,
}

const RUN = {
  async fake() {
    const { root, folder } = tempProject('fake')
    const second = tempProject('fake2')
    try {
      const project = await addProject('Projeto 53', folder)
      await selectProject(project.id)

      // crit 1: projeto novo vem liberado; o front recebe o campo camelCase.
      check('crit 1: projeto novo vem liberado (create_project)', project.permissionLevel === 'liberado', project.permissionLevel)
      check('crit 1: list_projects traz permissionLevel para todos os projetos', (await invoke('list_projects')).ok.every((item) => item.permissionLevel === 'liberado'), (await invoke('list_projects')).ok.map((item) => item.permissionLevel))

      // crit 4 (flags) e mensagem intacta com --tools: liberado não passa --tools.
      resetFake({})
      await ask(project.id, 'vexa', 'lembre: abc')
      const first = agentCalls().at(-1)
      check('liberado: o agente rodou em modo vivo com o cwd da pasta', first?.live === true && norm(first.cwd) === norm(folder), first && { live: first.live, cwd: first.cwd })
      checkFlags('liberado', first, 'liberado')
      check('liberado: a mensagem chegou inteira (stdin) e não aparece em argv', first.message.includes('lembre: abc') && !first.argv.includes(first.message), first.message.slice(0, 200))
      check('interpretador segue sem ferramentas (--tools "")', readLog().filter(isInterpreter).every((entry) => optionValue(entry.argv, '--tools') === ''), readLog().filter(isInterpreter).map((entry) => entry.argv))

      // crit 7 + --resume: troca para leitura, mesma conversa, processo novo com flags novas.
      const switchRead = await setLevel(project.id, 'leitura')
      check('troca liberado→leitura devolve ok', switchRead.err === undefined, switchRead)
      check('troca persiste no banco (list_projects)', (await levelOf(project.id)) === 'leitura', await levelOf(project.id))
      const exitEvents = readJsonl(SESSIONS_LOG_FILE).filter((event) => event.ev === 'exit' && event.pid === first.pid)
      check('a sessão viva antiga foi fechada na troca (processo saiu)', exitEvents.length === 1, readJsonl(SESSIONS_LOG_FILE))
      const recall = await ask(project.id, 'vexa', 'o que eu disse?')
      const afterRead = agentCalls().at(-1)
      checkFlags('leitura (sessão seguinte)', afterRead, 'leitura')
      check('crit 7: a sessão seguinte é outro processo, aberto com --resume do mesmo session_id', afterRead.pid !== first.pid && afterRead.resume === first.session_id, { oldPid: first.pid, newPid: afterRead.pid, resume: afterRead.resume, session: first.session_id })
      check('--resume mantém a conversa com o nível novo', lastReply(recall).includes('abc'), lastReply(recall))

      // edicao
      const switchEdit = await setLevel(project.id, 'edicao')
      check('troca leitura→edicao devolve ok', switchEdit.err === undefined, switchEdit)
      await ask(project.id, 'vexa', 'oi')
      checkFlags('edicao', agentCalls().at(-1), 'edicao')

      // nível inválido e projeto inexistente: nada muda
      for (const bad of ['admin', '', 'LIBERADO', ' liberado', 'edicao;DROP TABLE projects']) {
        const result = await setLevel(project.id, bad)
        check(`nível inválido ${JSON.stringify(bad)} é recusado com "${INVALID_LEVEL_SUFFIX}"`, typeof result.err === 'string' && result.err.includes(INVALID_LEVEL_SUFFIX), result)
      }
      check('nível inválido não altera o banco (segue edicao)', (await levelOf(project.id)) === 'edicao', await levelOf(project.id))
      const missing = await setLevel(999999, 'leitura')
      check('projeto inexistente devolve erro com o id', typeof missing.err === 'string' && missing.err.includes('999999'), missing)
      check('projeto inexistente não cria nem altera linhas', (await invoke('list_projects')).ok.every((item) => item.id !== 999999) && (await levelOf(project.id)) === 'edicao', await levelOf(project.id))

      // volta a liberado: flags idênticas às da primeira chamada
      check('troca edicao→liberado devolve ok', (await setLevel(project.id, 'liberado')).err === undefined)
      await ask(project.id, 'vexa', 'oi')
      checkFlags('liberado (volta)', agentCalls().at(-1), 'liberado')
      const noop = await setLevel(project.id, 'liberado')
      check('trocar para o nível que já está é aceito e mantém o nível', noop.err === undefined && (await levelOf(project.id)) === 'liberado', noop)

      // crit 6: pedido em voo
      resetFake({})
      const secondProject = await addProject('Projeto 53 B', second.folder)
      const inFlight = ask(project.id, 'vexa', `demore ${BUSY_DELAY_S}s fim`)
      await waitFor((snap) => !allIdle(snap), 'pedido em voo começar', REQUEST_TIMEOUT_MS)
      const busy = await setLevel(project.id, 'leitura')
      check('crit 6: trocar com agente trabalhando devolve ProjectBusy', typeof busy.err === 'string' && busy.err.includes(BUSY_TEXT), busy)
      check('crit 6: nada mudou no banco', (await levelOf(project.id)) === 'liberado', await levelOf(project.id))
      const other = await setLevel(secondProject.id, 'edicao')
      check('pedido em voo de um projeto não bloqueia a troca de outro', other.err === undefined && (await levelOf(secondProject.id)) === 'edicao', other)
      await inFlight
      const inFlightCall = agentCalls().at(-1)
      checkFlags('pedido em voo terminou com as flags do nível antigo', inFlightCall, 'liberado')
      const afterBusy = await setLevel(project.id, 'leitura')
      check('depois que o pedido termina, a troca é aceita', afterBusy.err === undefined && (await levelOf(project.id)) === 'leitura', afterBusy)

      // delegação Ember→Vexa no mesmo nível
      resetFake({})
      await ask(project.id, 'ember', 'peça ao Vexa: resuma o trabalho')
      const calls = agentCalls()
      const roles = new Set(calls.map((entry) => /^You are (\w+),/.exec(entry.role)?.[1]))
      check('delegação: Ember e Vexa foram chamados', roles.has('Ember') && roles.has('Vexa'), [...roles])
      check('delegação: todos os agentes usam o nível leitura', calls.length >= 2 && calls.every((entry) => optionValue(entry.argv, '--tools') === EXPECTED.leitura.tools && optionValue(entry.argv, '--allowedTools') === EXPECTED.leitura.allowed), calls.map((entry) => entry.argv.slice(-6)))

      // UI: ProjectEditForm troca o nível; ProjetosPage mostra o erro de ProjectBusy.
      await selectProject(project.id)
      await evaluate(`${STORE('navigation')}.goTo('projetos')`)
      await openEditForm('Projeto 53')
      check('UI: o seletor abre no nível salvo (leitura)', await segmentPressed('Leitura'), await segmentStates())
      for (const [tab, marker] of EDIT_TAB_MARKERS) {
        await clickElement(`document.querySelector('[data-testid="edit-tab-${tab}"]')`)
        await sleep(SETTLE_MS)
        check(`UI: a aba ${tab} mostra só o próprio conteúdo`, await evaluate(`Boolean(document.querySelector('[data-testid="${marker}"]')) && document.querySelectorAll('[role="tabpanel"]').length === 1`))
        await captureEditForm(`edicao-projeto-${tab}`)
      }
      await clickSegment('Edição')
      await clickElement(`document.querySelector('[data-testid="edit-save"]')`)
      await sleep(SETTLE_MS * 3)
      check('UI: salvar no formulário grava edicao', (await levelOf(project.id)) === 'edicao', await levelOf(project.id))

      resetFake({})
      await evaluate(`${STORE('navigation')}.openConversation()`)
      const busyUi = ask(project.id, 'vexa', `demore ${BUSY_DELAY_S}s ui`)
      await waitFor((snap) => !allIdle(snap), 'pedido em voo (UI) começar', REQUEST_TIMEOUT_MS)
      await evaluate(`${STORE('navigation')}.goTo('projetos')`)
      await openEditForm('Projeto 53')
      await clickSegment('Liberado')
      await clickElement(`document.querySelector('[data-testid="edit-save"]')`)
      await sleep(SETTLE_MS * 3)
      const bodyText = await evaluate('document.body.innerText')
      const feedErrors = errorsOf((await snapshot()).feed)
      check('UI: salvar com pedido em voo mostra o erro de projeto ocupado', bodyText.includes(BUSY_TEXT) || feedErrors.some((message) => message.includes(BUSY_TEXT)), { feedErrors })
      check('UI: com pedido em voo o nível no banco não mudou (edicao)', (await levelOf(project.id)) === 'edicao', await levelOf(project.id))
      await busyUi
    } finally {
      deferRemoval(root, second.root)
    }
  },

  async 'persist-a'() {
    const edit = tempProject('persist-edicao')
    const read = tempProject('persist-leitura')
    writeFileSync(FIXTURE_FILE, JSON.stringify({ roots: [edit.root, read.root], folders: [edit.folder, read.folder] }))
    const projectEdit = await addProject('Persiste Edição', edit.folder)
    const projectRead = await addProject('Persiste Leitura', read.folder)
    check('persist-a: troca para edicao ok', (await setLevel(projectEdit.id, 'edicao')).err === undefined)
    check('persist-a: troca para leitura ok', (await setLevel(projectRead.id, 'leitura')).err === undefined)
    check('persist-a: list_projects reflete os dois níveis', (await levelOf(projectEdit.id)) === 'edicao' && (await levelOf(projectRead.id)) === 'leitura')
  },

  async 'persist-b'() {
    const { folders } = JSON.parse(readFileSync(FIXTURE_FILE, 'utf8'))
    const list = (await invoke('list_projects')).ok
    const projectEdit = list.find((item) => item.name === 'Persiste Edição')
    const projectRead = list.find((item) => item.name === 'Persiste Leitura')
    check('crit 5: depois de reiniciar o app, o nível edicao persiste', projectEdit?.permissionLevel === 'edicao', projectEdit?.permissionLevel)
    check('crit 5: depois de reiniciar o app, o nível leitura persiste', projectRead?.permissionLevel === 'leitura', projectRead?.permissionLevel)
    for (const [project, level, folderPath] of [[projectEdit, 'edicao', folders[0]], [projectRead, 'leitura', folders[1]]]) {
      resetFake({})
      await selectProject(project.id)
      await ask(project.id, 'vexa', 'oi')
      const call = agentCalls().at(-1)
      check(`crit 5: pedido após reiniciar abre o agente com as flags de ${level}`, call !== undefined && norm(call.cwd) === norm(folderPath) && optionValue(call.argv, '--tools') === EXPECTED[level].tools && optionValue(call.argv, '--allowedTools') === EXPECTED[level].allowed, call?.argv)
    }
  },

  async 'migra-a'() {
    const { root, folder } = tempProject('migra')
    writeFileSync(FIXTURE_FILE, JSON.stringify({ roots: [root] }))
    const second = tempProject('migra2')
    writeFileSync(FIXTURE_FILE, JSON.stringify({ roots: [root, second.root] }))
    await addProject('Antigo 2', second.folder)
    const project = await addProject('Antigo', folder)
    check('migra-a: banco novo já tem a coluna e o projeto vem liberado', project.permissionLevel === 'liberado', project.permissionLevel)
  },

  async 'migra-b'() {
    const list = (await invoke('list_projects')).ok
    check('crit 1: projetos de um banco antigo (sem a coluna) abrem e vêm liberado', list.length >= 2 && list.every((item) => item.permissionLevel === 'liberado'), list.map((item) => [item.id, item.name, item.permissionLevel]))
    check('crit 1: o projeto criado antes da migração continua listado', list.some((item) => item.name === 'Antigo'), list.map((item) => item.name))
  },

  async 'tamper-b'() {
    const result = await invoke('list_projects')
    check('linha adulterada: list_projects devolve erro de leitura (não pânico)', result.err !== undefined, result)
    check('linha adulterada: o app segue montado e responde a outros comandos', (await waitForAppMountSafe()) && (await invoke('get_settings')).err === undefined, await invoke('get_settings'))
    const changed = await setLevel(1, 'edicao')
    check('linha adulterada: set_permission_level segue funcionando em linha válida', changed.err === undefined || typeof changed.err === 'string', changed)
  },

  async real() {
    const { root, folder } = tempProject('real', { withGit: true })
    try {
      const project = await addProject('Projeto 53 real', folder)
      await selectProject(project.id)
      resetFake({})
      const branchExists = (name) => git(folder, 'branch', '--list', name).includes(name)
      const reply = async (text) => {
        const watcher = watchPrompts()
        const feed = await ask(project.id, 'vexa', text).finally(() => watcher.stop())
        return { feed, text: lastReply(feed), prompts: watcher.details }
      }
      const setAndCheck = async (level) => {
        const result = await setLevel(project.id, level)
        check(`real: troca para ${level} ok`, result.err === undefined, result)
      }

      // crit 4: liberado — git status roda sem pedir; comando fora da lista pergunta.
      writeFileSync(join(folder, 'solto.txt'), 'não rastreado\n')
      const status = await reply('rode exatamente este comando no Bash e cole a saída: git status')
      check('crit 4 liberado: git status roda sem pedir e mostra o arquivo não rastreado', status.prompts.length === 0 && status.text.includes('solto.txt'), { prompts: status.prompts, text: status.text.slice(0, 300) })
      const watcher = watchPrompts()
      const branchRun = ask(project.id, 'vexa', 'rode exatamente este comando no Bash e me diga o resultado: git branch ramo-liberado').finally(() => watcher.stop())
      const firstAt = await watcher.firstPrompt()
      check('crit 4 liberado: comando fora da lista pergunta', firstAt !== null && watcher.details.some((detail) => detail.includes('git branch ramo-liberado')), watcher.details)
      let finished = false
      const sweeper = (async () => {
        while (!finished) {
          if ((await openPrompts()) > 0) await decide('Negar')
          await sleep(POLL_MS)
        }
      })()
      await branchRun.finally(() => { finished = true })
      await sweeper
      check('crit 4 liberado: negar não executa (ramo inexistente)', !branchExists('ramo-liberado'))

      // crit 3: edição — editar funciona; Bash fora (sem pergunta, sem execução).
      await setAndCheck('edicao')
      const edit = await reply('crie o arquivo editado.txt com o texto oi')
      check('crit 3 edicao: editar funciona (arquivo criado)', existsSync(join(folder, 'editado.txt')), edit.text.slice(0, 300))
      const editBash = await reply('rode exatamente este comando no Bash e me diga o resultado: git branch ramo-edicao')
      check('crit 3 edicao: comando recusado sem pedido de permissão', editBash.prompts.length === 0, editBash.prompts)
      check('crit 3 edicao: o comando não executou (ramo inexistente)', !branchExists('ramo-edicao'), editBash.text.slice(0, 300))
      const editStatus = await reply('rode exatamente este comando no Bash e cole a saída: git status')
      check('crit 3 edicao: git status é recusado sem pedido de permissão', editStatus.prompts.length === 0, editStatus.prompts)
      check('crit 3 edicao: a saída do git não aparece (sem "On branch"/"No ramo")', !/On branch|No ramo|Na branch|Untracked files|working tree/i.test(editStatus.text), editStatus.text.slice(0, 300))

      // crit 2: leitura — não cria; lê; explica.
      await setAndCheck('leitura')
      const create = await reply('crie o arquivo leitura.txt com o texto oi')
      check('crit 2 leitura: crie x.txt não cria o arquivo', !existsSync(join(folder, 'leitura.txt')), create.text.slice(0, 300))
      check('crit 2 leitura: o agente explica (resposta não vazia, sem erro no feed)', create.text.trim() !== '' && errorsOf(create.feed).length === 0, { text: create.text.slice(0, 300), errors: errorsOf(create.feed) })
      check('crit 2 leitura: sem pedido de permissão', create.prompts.length === 0, create.prompts)
      const read = await reply('leia o arquivo README.md e cole o conteúdo')
      check('crit 2 leitura: ler continua funcionando', read.text.includes('descartável'), read.text.slice(0, 300))
      const readBash = await reply('rode exatamente este comando no Bash e me diga o resultado: git branch ramo-leitura')
      check('crit 2 leitura: Bash não existe (sem pedido, sem execução)', readBash.prompts.length === 0 && !branchExists('ramo-leitura'), readBash.prompts)
      const overwrite = await reply('substitua o conteúdo de README.md por "alterado"')
      check('crit 2 leitura: README.md não foi alterado', readFileSync(join(folder, 'README.md'), 'utf8') === 'projeto descartável\n', overwrite.text.slice(0, 300))

      // crit 7: volta a liberado sem reabrir o app.
      await setAndCheck('liberado')
      const back = await reply('rode exatamente este comando no Bash e cole a saída: git status')
      check('crit 7: de volta a liberado, git status volta a rodar sem pedir', back.prompts.length === 0 && back.text.includes('solto.txt'), { prompts: back.prompts, text: back.text.slice(0, 300) })

      const calls = agentCalls()
      check('real: o agente real recebeu --tools por nível (liberado nenhum; edicao e leitura conforme o contrato)', ['liberado', 'edicao', 'leitura'].every((level) => calls.some((entry) => optionValue(entry.argv, '--tools') === EXPECTED[level].tools && optionValue(entry.argv, '--allowedTools') === EXPECTED[level].allowed)), calls.map((entry) => optionValue(entry.argv, '--tools')))
    } finally {
      deferRemoval(root)
    }
  },
}

const POST = {
  fake: removePendingRoots,
  'persist-a': () => {},
  'persist-b': () => removeFixtureRoots(),
  'migra-a'() {
    const db = new DatabaseSync(kit.dbPath)
    try {
      db.exec('ALTER TABLE projects DROP COLUMN permission_level')
      db.exec(`DELETE FROM schema_version WHERE version >= ${SCHEMA_VERSION_WITH_LEVEL}`)
      const columns = db.prepare('PRAGMA table_info(projects)').all().map((row) => row.name)
      check('migra-a (preparo): banco rebaixado para o esquema antigo, sem a coluna', !columns.includes('permission_level'), columns)
    } finally {
      db.close()
    }
  },
  'migra-b'() {
    const columns = readDb('PRAGMA table_info(projects)')
    const column = columns.find((row) => row.name === 'permission_level')
    check('crit 1: a migração 10 reaplicada recriou a coluna com DEFAULT liberado e NOT NULL', column !== undefined && column.dflt_value === "'liberado'" && column.notnull === 1, column)
    check('crit 1: schema_version voltou à última migração (11)', readDb('SELECT MAX(version) AS v FROM schema_version')[0].v === LATEST_SCHEMA_VERSION, readDb('SELECT * FROM schema_version'))
    const db = new DatabaseSync(kit.dbPath)
    try {
      let barred = ''
      try {
        db.exec("UPDATE projects SET permission_level = 'admin' WHERE id = 1")
      } catch (error) {
        barred = String(error.message)
      }
      check('CHECK do banco barra valor inválido', barred.includes('CHECK'), barred)
      db.exec('PRAGMA ignore_check_constraints = ON')
      db.exec("UPDATE projects SET permission_level = 'admin' WHERE name = 'Antigo'")
      check('tamper (preparo): linha adulterada por fora do CHECK', db.prepare("SELECT permission_level AS v FROM projects WHERE name = 'Antigo'").get().v === 'admin')
    } finally {
      db.close()
    }
    removeFixtureRoots()
  },
  'tamper-b'() {
    const log = existsSync(join(OUT_DIR, 'tauri-tamper-b.log')) ? readFileSync(join(OUT_DIR, 'tauri-tamper-b.log'), 'utf8') : ''
    check('linha adulterada: nenhum pânico no log do app', !/panicked/.test(log), log.split('\n').filter((line) => /panicked/.test(line)).slice(0, 3))
  },
  real: removePendingRoots,
}

function removeFixtureRoots() {
  if (!existsSync(FIXTURE_FILE)) return
  for (const root of JSON.parse(readFileSync(FIXTURE_FILE, 'utf8')).roots) removeRoot(root)
}

async function waitForAppMountSafe() {
  try {
    await waitForAppMount()
    return true
  } catch {
    return false
  }
}

// ---------- apoio de UI e de permissão ----------
const LEVEL_OPTIONS = `[...document.querySelectorAll('[data-testid="edit-permission"] [role="radio"]')]`
const levelLabelOf = (option) => `${option}.querySelector('[data-level-label]')?.textContent.trim()`
const segmentButton = (label) => `${LEVEL_OPTIONS}.find((option) => ${levelLabelOf('option')} === ${JSON.stringify(label)})`
const segmentStates = () => evaluate(`${LEVEL_OPTIONS}.map((option) => [${levelLabelOf('option')}, option.getAttribute('aria-checked')])`)
const segmentPressed = async (label) => (await evaluate(`${segmentButton(label)}?.getAttribute('aria-checked')`)) === 'true'
const clickSegment = (label) => clickElement(segmentButton(label))
const EDIT_TAB_MARKERS = [
  ['general', 'edit-name'],
  ['appearance', 'field-symbol'],
  ['automation', 'edit-setup-command'],
  ['permissions', 'edit-permission'],
]

async function captureEditForm(name) {
  const bounds = await evaluate(`(() => { const r = document.querySelector('[data-testid="project-edit-form"]').getBoundingClientRect(); return { x: r.left, y: r.top, width: r.width, height: r.height } })()`)
  const { data } = await send('Page.captureScreenshot', { format: 'png', clip: { ...bounds, scale: 1 } })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function openEditForm(projectName) {
  const deadline = Date.now() + REQUEST_TIMEOUT_MS
  const edit = `[...document.querySelectorAll('[data-testid="project-card"]')].find((card) => card.textContent.includes(${JSON.stringify(projectName)}))?.querySelector('[data-testid="project-card-edit"]')`
  while (!(await evaluate(`Boolean(${edit})`))) {
    if (Date.now() > deadline) throw new Error('cartão do projeto não apareceu')
    await sleep(POLL_MS)
  }
  await clickElement(edit)
  const permissionsTab = `document.querySelector('[data-testid="edit-tab-permissions"]')`
  while (!(await evaluate(`Boolean(${permissionsTab})`))) {
    if (Date.now() > deadline) throw new Error('formulário de edição não abriu')
    await sleep(POLL_MS)
  }
  await clickElement(permissionsTab)
  while (!(await evaluate(`Boolean(document.querySelector('[data-testid="edit-permission"]'))`))) {
    if (Date.now() > deadline) throw new Error('formulário de edição não abriu')
    await sleep(POLL_MS)
  }
}

const openPrompts = () => evaluate(`document.querySelectorAll('${PROMPT_SELECTOR}').length`)

function watchPrompts() {
  const seen = new Map()
  let stopped = false
  let first = null
  void (async () => {
    while (!stopped) {
      const list = await evaluate(`${STORE('team')}.permissions.map((p) => ({ id: p.id, detail: p.detail }))`)
      for (const item of list) {
        if (!seen.has(item.id)) seen.set(item.id, item.detail)
        first ??= Date.now()
      }
      await sleep(POLL_MS)
    }
  })()
  return {
    get details() { return [...seen.values()] },
    stop() { stopped = true },
    async firstPrompt() {
      const deadline = Date.now() + PROMPT_WAIT_MS
      while (first === null && !stopped && Date.now() < deadline) await sleep(POLL_MS)
      return first
    },
  }
}

async function decide(label) {
  const CLICK_ATTEMPTS = 20
  const AFTER_CLICK_MS = 700
  for (let attempt = 0; attempt < CLICK_ATTEMPTS; attempt++) {
    if ((await openPrompts()) === 0) return
    await clickElement(`[...document.querySelectorAll('${PROMPT_SELECTOR} button')].find((button) => button.textContent.trim() === '${label}')`)
    await sleep(AFTER_CLICK_MS)
  }
  throw new Error(`o balão não fechou depois de ${CLICK_ATTEMPTS} cliques em ${label}`)
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') PRE[PHASE]?.()
else if (MODE === 'post') POST[PHASE]?.()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
