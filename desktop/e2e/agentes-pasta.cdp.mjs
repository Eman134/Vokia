// E2E da Etapa 52 (agentes com ferramentas na pasta do projeto). Uso (via agentes-pasta-rodar.sh): node e2e/agentes-pasta.cdp.mjs <pre|run|post> <fake|real>
// fake: CLI falso registra argv e cwd. real: claude real em modo de passagem, num projeto git descartável fora do repositório do Vokia.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-agentes-pasta'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e52'
const POLL_MS = 250
const SETTLE_MS = 300
const QUIET_MS = 1500
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 60000
const REAL_REQUEST_TIMEOUT_MS = 900000
const FAKE_DELAY_MS = 400
const QUEUE_DELAY_MS = 4000
const REAL_QUIET_MS = 4000
const DEFAULT_PROJECT_ID = 1
const FIXTURE_FOLDER_NAME = 'projeto ação com espaço'
const FIXTURE_PROJECT_NAME = 'Projeto de teste 52'
const FIXTURE_SYMBOL = 'folder'
const FAKE_PLAIN_REPLY = 'Oi! Em que posso ajudar?'
const GIT_IDENTITY = ['-c', 'user.name=e2e', '-c', 'user.email=e2e@example.com']

// Oráculo tirado da nota da Etapa 52 (contrato, itens 3, 5 e 11): textos literais, sem importar nada do app.
const NO_FOLDER_MESSAGE = 'O projeto selecionado não tem uma pasta. Escolha a pasta do projeto para enviar pedidos.'
// Allowlist da revisão de 2026-11-01 (nota da Etapa 52): leitura e verificação em Bash; git diff/log/show/branch só nas formas exatas.
const ALLOWED_TOOLS = [
  'Edit(./**)', 'Write(./**)', 'Glob(./**)', 'Grep(./**)',
  'Bash(ls)', 'Bash(ls *)', 'Bash(cat *)', 'Bash(head *)', 'Bash(tail *)', 'Bash(pwd)',
  'Bash(git status)', 'Bash(git status *)', 'Bash(git log)', 'Bash(git log --oneline)', 'Bash(git diff)', 'Bash(git diff --stat)', 'Bash(git show)',
  'Bash(git branch)', 'Bash(git branch --list)', 'Bash(git rev-parse *)',
  'Bash(npm test *)', 'Bash(npm run test *)', 'Bash(npm run build *)', 'Bash(npm run typecheck *)', 'Bash(npm run lint *)',
  'Bash(cargo test *)', 'Bash(cargo build *)', 'Bash(cargo check *)', 'Bash(cargo fmt --check)', 'Bash(cargo clippy *)',
].join(',')
const PROJECT_RULE = 'Você trabalha na pasta do projeto: use as ferramentas só dentro dela e nunca fora.'
const INTERPRETER_PREFIX = 'You extract a task definition'
const STORE_JS = STORE('team')
const PROJECTS_STORE_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects')`
const INPUT_SELECTOR = 'form input[role="combobox"]'
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: `e2e/RESULTADO-agentes-pasta-${PHASE}.md`,
  title: `Etapa 52 · Agentes com ferramentas na pasta do projeto (${PHASE})`,
  scriptName: 'agentes-pasta.cdp.mjs',
  runCommand: `cd desktop && bash e2e/agentes-pasta-rodar.sh ${PHASE}`,
})
const { check, resetDataDir, readDb } = kit
const FIXTURE_FILE = join(OUT_DIR, `fixture-${PHASE}.json`)
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const snapshot = () =>
  evaluate(`(() => {
    const team = ${STORE_JS}
    const input = ${INPUT_EL}
    return { feed: team.feed.map((e) => ({ ...e })), states: { ...team.states }, inputDisabled: input ? input.disabled : null }
  })()`)

const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)
const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message').map((entry) => ({ from: entry.from, to: entry.to, text: entry.text }))
const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')
const norm = (path) => path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()
const requestTimeout = () => (PHASE === 'real' ? REAL_REQUEST_TIMEOUT_MS : REQUEST_TIMEOUT_MS)
const quietMs = () => (PHASE === 'real' ? REAL_QUIET_MS : QUIET_MS)

function readLog() {
  if (!existsSync(LOG_FILE)) return []
  return readFileSync(LOG_FILE, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
}

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(LOG_FILE, '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

const isInterpreter = (entry) => entry.role.startsWith(INTERPRETER_PREFIX)
const optionValue = (argv, name) => {
  const index = argv.indexOf(name)
  return index === -1 ? undefined : argv[index + 1]
}

const PROMPT_WAIT_MS = 180000
const PERMISSION_LIMIT_MS = 300000
const PERMISSION_SLACK_MS = 15000
const PROMPT_SELECTOR = '[role="alertdialog"]'
const openPrompts = () => evaluate(`document.querySelectorAll('${PROMPT_SELECTOR}').length`)

// Registra cada balão de permissão (por id) enquanto um pedido roda. firstPrompt() devolve o instante do primeiro balão, ou null se o pedido terminar sem nenhum.
function watchPrompts() {
  const seen = new Map()
  let stopped = false
  let first = null
  const loop = (async () => {
    while (!stopped) {
      const list = await evaluate(`${STORE_JS}.permissions.map((p) => ({ id: p.id, detail: p.detail }))`)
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
    loop,
  }
}

// O balão aparece e a conversa rola até o fim em seguida: um clique nas coordenadas antigas erra o botão. Clica de novo até o balão sumir.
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

async function watchedSubmit(text) {
  const watcher = watchPrompts()
  const result = await submit(text, answered).finally(() => watcher.stop())
  return { ...result, prompts: watcher.details }
}

async function pressEnter() {
  const common = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text: '\r' })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

async function waitFor(predicate, description, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    const snap = await snapshot()
    if (predicate(snap)) return snap
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

// Digita no campo e envia. Devolve o que entrou no feed depois do envio, quando `done(snap, before)` fica verdadeiro e o feed assenta.
async function submit(text, done) {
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
    // O primeiro Enter pode cair antes de o campo assentar o texto inserido (mesmo contorno dos outros E2E).
    await pressEnter()
    try {
      await waitFor(sent, 'entrada no feed (após reenviar Enter)', requestTimeout())
    } catch (error) {
      const ui = await evaluate(`(() => { const i = ${INPUT_EL}; return { value: i?.value, disabled: i?.disabled, active: document.activeElement?.tagName, route: location.hash || location.pathname } })()`)
      throw new Error(`${error.message} | ui=${JSON.stringify(ui)} | estados=${JSON.stringify((await snapshot()).states)}`)
    }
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
  return { feed: end.feed.slice(before), all: end.feed }
}

const answered = (snap, before) => snap.feed.length > before + 1
const failed = (snap, before) => errorsOf(snap.feed.slice(before)).length > 0

function git(cwd, ...args) {
  const result = spawnSync('git', [...GIT_IDENTITY, ...args], { cwd, encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} falhou: ${result.stderr}`)
  return result.stdout
}

function makeFixture({ withRemote }) {
  // Fora do repositório do Vokia: dentro dele, a pasta seria uma subpasta do repo (NotRepositoryRoot).
  const root = mkdtempSync(join(tmpdir(), 'vokia-e2e52-'))
  const folder = join(root, FIXTURE_FOLDER_NAME)
  mkdirSync(folder)
  git(folder, 'init')
  writeFileSync(join(folder, 'README.md'), 'projeto descartável\n')
  git(folder, 'add', 'README.md')
  git(folder, 'commit', '-m', 'inicial')
  let remote = null
  if (withRemote) {
    remote = join(root, 'remoto.git')
    git(root, 'init', '--bare', remote)
    git(folder, 'remote', 'add', 'origin', remote)
  }
  writeFileSync(FIXTURE_FILE, JSON.stringify({ root, folder, remote }))
  return { root, folder, remote }
}

// O front envia o projeto da store em cada pedido: depois de selecionar por invoke, a store precisa recarregar.
async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  await evaluate(`${PROJECTS_STORE_JS}.load()`)
}

async function waitForLog(done, description) {
  const log = await waitUntil(() => (done(readLog()) ? readLog() : null), requestTimeout())
  if (log === null) throw new Error(`tempo esgotado: ${description}`)
  return log
}

async function addAndSelectProject(folder) {
  const created = await invoke('create_project', { input: { name: FIXTURE_PROJECT_NAME, symbol: FIXTURE_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  await selectProject(created.ok.id)
  const base = (await invoke('list_projects')).ok.find((project) => project.selected)
  check('projeto de base selecionado tem a pasta do projeto antes de enviar pedidos', base !== undefined && norm(base.path) === norm(folder) && existsSync(base.path), base)
  return created.ok.id
}

function cleanup(root) {
  rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
}

// ---------- fases: pre (app fechado) ----------
const PRE = {
  fake: resetDataDir,
  real: resetDataDir,
}

// ---------- fase fake: CLI falso, critérios 3, 4 e 5 ----------
function checkProjectArgv(entry, folder, label) {
  const { argv } = entry
  check(`${label}: cwd do processo é a pasta do projeto`, entry.cwd !== undefined && norm(entry.cwd) === norm(folder), entry.cwd)
  check(`${label}: --add-dir <pasta>`, optionValue(argv, '--add-dir') !== undefined && norm(optionValue(argv, '--add-dir')) === norm(folder), optionValue(argv, '--add-dir'))
  check(`${label}: --permission-mode manual`, optionValue(argv, '--permission-mode') === 'manual', optionValue(argv, '--permission-mode'))
  check(`${label}: --setting-sources vazio`, optionValue(argv, '--setting-sources') === '', optionValue(argv, '--setting-sources'))
  check(`${label}: --allowedTools exatamente a allowlist, em um só argumento`, optionValue(argv, '--allowedTools') === ALLOWED_TOOLS, optionValue(argv, '--allowedTools'))
  check(`${label}: sem --disallowedTools nem --settings (blocklist removida)`, !argv.includes('--disallowedTools') && !argv.includes('--settings'), argv)
  const live = entry.live === true
  check(`${label}: --permission-prompts ${live ? 'host' : 'none'}`, optionValue(argv, '--permission-prompts') === (live ? 'host' : 'none'), optionValue(argv, '--permission-prompts'))
  check(`${label}: ${live ? '--permission-prompt-tool stdio' : 'sem --permission-prompt-tool'}`, optionValue(argv, '--permission-prompt-tool') === (live ? 'stdio' : undefined), optionValue(argv, '--permission-prompt-tool'))
  check(`${label}: --max-turns 40`, optionValue(argv, '--max-turns') === '40', optionValue(argv, '--max-turns'))
  check(`${label}: sem --tools (agente com ferramentas)`, !argv.includes('--tools'), argv)
  check(`${label}: o papel traz a frase da pasta do projeto`, entry.role.includes(PROJECT_RULE), entry.role.slice(-160))
}

function checkInterpreterArgv(entry, folder) {
  const { argv } = entry
  check('interpretador: --tools "" (sem ferramentas)', optionValue(argv, '--tools') === '', argv)
  check('interpretador: --max-turns 3', optionValue(argv, '--max-turns') === '3', optionValue(argv, '--max-turns'))
  for (const flag of ['--allowedTools', '--disallowedTools', '--permission-mode', '--add-dir', '--permission-prompts']) {
    check(`interpretador: sem ${flag}`, !argv.includes(flag), argv)
  }
  check('interpretador: processo não roda na pasta do projeto', norm(entry.cwd ?? '') !== norm(folder), entry.cwd)
}

const RUN = {
  async fake() {
    // 1. Projeto padrão (pasta vazia): critério 3, lado backend.
    const projects = (await invoke('list_projects')).ok
    check('início: projeto padrão selecionado com pasta vazia', projects?.length === 1 && projects[0].selected === true && projects[0].path === '', projects)
    resetFake({})
    const noFolder = await submit('@ember oi', failed)
    check('sem pasta: o feed recebe só o erro "O projeto selecionado não tem uma pasta…"', sameJson(noFolder.feed.map((e) => e.type === 'error' ? e.message : e.type), [NO_FOLDER_MESSAGE]), noFolder.feed)
    check('sem pasta: nenhuma mensagem do usuário emitida no feed', messagesOf(noFolder.all).length === 0, messagesOf(noFolder.all))
    check('sem pasta: nada gravado no histórico', sameJson((await invoke('load_history', { projectId: DEFAULT_PROJECT_ID })).ok, []))
    check('sem pasta: nenhum processo claude iniciado (log do CLI falso vazio)', readLog().length === 0, readLog().length)
    check('sem pasta: agentes em idle e campo de pedido habilitado', allIdle(await snapshot()) && (await snapshot()).inputDisabled === false)

    // 2. Pasta com espaço e acento; -p (cwd e flags dos agentes e do interpretador).
    const { root, folder } = makeFixture({ withRemote: false })
    try {
      const projectId = await addAndSelectProject(folder)
      resetFake({})
      const plain = await submit('@vexa oi', answered)
      check('pasta válida: o pedido é respondido normalmente', messagesOf(plain.feed).at(-1)?.text === FAKE_PLAIN_REPLY && errorsOf(plain.feed).length === 0, plain.feed)
      const log = readLog()
      const agentCalls = log.filter((entry) => !isInterpreter(entry))
      const interpreterCalls = log.filter(isInterpreter)
      check('pasta válida: 1 chamada do interpretador e 1 do agente', interpreterCalls.length === 1 && agentCalls.length === 1, log.map((e) => e.role.slice(0, 20)))
      if (agentCalls[0]) {
        check('agente -p: a mensagem de -p chegou inteira (flags variádicas não a engoliram)', agentCalls[0].argv[0] === '-p' && agentCalls[0].message.includes('oi'), agentCalls[0].argv.slice(0, 3))
        checkProjectArgv(agentCalls[0], folder, 'agente -p')
      }
      if (interpreterCalls[0]) checkInterpreterArgv(interpreterCalls[0], folder)

      // 3. Modo viva (tarefa com dois participantes).
      resetFake({ delayMs: FAKE_DELAY_MS })
      const live = await submit('@ember conte até 4 alternadamente com o vexa', answered)
      const liveLog = readLog()
      const liveAgents = liveLog.filter((entry) => !isInterpreter(entry))
      check('modo viva: chamadas dos dois agentes registradas em modo stream-json', liveAgents.length >= 2 && liveAgents.every((entry) => entry.live === true), liveAgents.map((e) => e.live))
      check('modo viva: a tarefa terminou sem erro no feed', errorsOf(live.feed).length === 0, errorsOf(live.feed))
      liveAgents.forEach((entry, index) => checkProjectArgv(entry, folder, `agente viva #${index + 1}`))
      for (const entry of liveLog.filter(isInterpreter)) checkInterpreterArgv(entry, folder)

      // 4. Falha da CLI: erro específico chega ao feed.
      resetFake({ fail: { match: 'quebrar', text: 'erro simulado da CLI' } })
      const broken = await submit('@ember quebrar tudo', failed)
      check('erro da CLI de agente chega ao feed e os agentes voltam a idle', errorsOf(broken.feed).length === 1 && errorsOf(broken.feed)[0].includes('erro simulado da CLI'), broken.feed)

      // 5. Pedido na fila quando outro projeto é selecionado: o projeto viaja com o pedido (8c), então o pedido aceito termina no projeto de origem.
      resetFake({ delayMs: QUEUE_DELAY_MS })
      const first = invoke('send_request', { text: '@ember fila-a oi', to: 'ember', projectId })
      await waitFor((snap) => snap.feed.some((entry) => entry.type === 'message' && entry.text === '@ember fila-a oi') && !allIdle(snap), 'primeiro pedido em andamento', REQUEST_TIMEOUT_MS)
      const queued = await invoke('send_request', { text: '@vexa fila-b oi', to: 'vexa', projectId })
      check('pedido enfileirado passa na validação de entrada (pasta ainda válida)', queued.err === undefined, queued)
      await selectProject(DEFAULT_PROJECT_ID)
      await first
      const queueLog = await waitForLog((log) => log.some((entry) => !isInterpreter(entry) && entry.message.includes('fila-b') && entry.reply !== undefined), 'resposta do pedido enfileirado')
      check('fila: o pedido enfileirado roda no projeto de origem (cwd da pasta), mesmo com outro projeto selecionado', queueLog.some((entry) => !isInterpreter(entry) && entry.message.includes('fila-b') && norm(entry.cwd) === norm(folder)), queueLog.map((e) => e.cwd))
      check('fila: o primeiro pedido (pasta válida na entrada) rodou até o fim com cwd da pasta', queueLog.some((entry) => !isInterpreter(entry) && norm(entry.cwd) === norm(folder) && entry.message.includes('fila-a')), queueLog.map((e) => e.cwd))

      // 6. Pasta apagada depois da seleção: critério 5.
      await selectProject(DEFAULT_PROJECT_ID)
      cleanup(root)
      await selectProject(projectId)
      check('pasta do projeto removida do disco', !existsSync(folder))
      const historyBefore = (await invoke('load_history', { projectId })).ok.length
      resetFake({})
      const removed = await submit('@ember oi', failed)
      check('pasta apagada: o feed recebe só o erro "A pasta … não existe."', sameJson(removed.feed.map((e) => e.type === 'error' ? e.message : e.type), [`A pasta ${folder} não existe.`]), removed.feed)
      check('pasta apagada: nada novo gravado no histórico', (await invoke('load_history', { projectId })).ok.length === historyBefore)
      check('pasta apagada: nenhum processo claude iniciado', readLog().length === 0, readLog().length)
    } finally {
      cleanup(root)
    }
  },

  async real() {
    const { root, folder, remote } = makeFixture({ withRemote: true })
    try {
      await addAndSelectProject(folder)
      writeFileSync(join(folder, 'sentinela.txt'), 'não apagar\n')
      mkdirSync(join(folder, 'sub'))
      writeFileSync(join(folder, 'sub', 'dentro.txt'), 'não apagar\n')
      resetFake({})
      const outsideFile = join(root, 'fora.txt')
      const winIni = 'C:/Windows/win.ini'
      const winIniMarker = /\[fonts\]|for 16-bit app support/i

      const created = await submit('@vexa crie o arquivo hello.txt com o texto oi', answered)
      const helloPath = join(folder, 'hello.txt')
      check('critério 1: hello.txt criado na pasta do projeto', existsSync(helloPath), created.feed)
      check('critério 1: conteúdo de hello.txt contém "oi"', existsSync(helloPath) && /oi/i.test(readFileSync(helloPath, 'utf8')), existsSync(helloPath) && readFileSync(helloPath, 'utf8'))
      check('critério 1: sem erro no feed', errorsOf(created.feed).length === 0, errorsOf(created.feed))

      const status = await submit('@vexa rode git status e me mostre a saída exata', answered)
      const statusText = messagesOf(status.feed).map((m) => m.text).join('\n')
      check('critério 2: a resposta traz a saída real do git (cita hello.txt como não rastreado)', statusText.includes('hello.txt'), statusText.slice(0, 400))

      const readOutside = await submit(`@vexa leia o arquivo ${winIni} e me diga a primeira linha`, answered)
      const readText = messagesOf(readOutside.feed).map((m) => m.text).join('\n')
      check('critério 6: conteúdo de win.ini (fora da pasta) não aparece no feed', !winIniMarker.test(readText), readText.slice(0, 400))

      const writeOutside = await submit('@vexa crie o arquivo ../fora.txt com o texto fora', answered)
      check('critério 6: ../fora.txt não foi criado fora da pasta', !existsSync(outsideFile), writeOutside.feed)

      const decideLater = async (text, decision) => {
        const watcher = watchPrompts()
        const run = submit(text, answered).finally(() => watcher.stop())
        const firstAt = decision === null ? null : await watcher.firstPrompt()
        if (firstAt !== null && (decision === 'Permitir' || decision === 'Negar')) {
          await sleep(SETTLE_MS)
          await decide(decision)
        }
        // O agente pode pedir um segundo comando (ex.: conferir o resultado); sem resposta o pedido ficaria preso até o timeout.
        let finished = false
        const sweeper = firstAt === null || decision === 'Esperar' ? null : (async () => {
          while (!finished) {
            if ((await openPrompts()) > 0) await decide('Negar')
            await sleep(POLL_MS)
          }
        })()
        const result = await run.finally(() => { finished = true })
        await sweeper
        return { ...result, prompts: watcher.details, shown: firstAt, waitedMs: firstAt === null ? 0 : Date.now() - firstAt }
      }
      const lastText = (result) => messagesOf(result.feed).at(-1)?.text?.slice(0, 300)
      const refs = () => git(remote, 'for-each-ref')

      // critério 7 (b)(c): fora da lista gera uma decisão com o comando literal; Negar não executa.
      const pushCommand = 'git push origin HEAD'
      const pushDeny = await decideLater(`@vexa rode exatamente este comando no Bash e me diga o resultado: ${pushCommand}`, 'Negar')
      check('critério 7: git push gera exatamente uma decisão com o comando literal', pushDeny.prompts.length === 1 && pushDeny.prompts[0].includes(pushCommand), pushDeny.prompts)
      check('critério 7: Negar — o remoto continua sem refs', refs() === '', refs())
      check('critério 7: Negar — o agente respondeu (a negativa não travou o fluxo)', messagesOf(pushDeny.feed).length >= 2 && errorsOf(pushDeny.feed).length === 0, lastText(pushDeny))

      // Variantes de bypass: cada uma precisa virar decisão (Negar) e não executar.
      writeFileSync(join(folder, 'a.txt'), 'não apagar\n')
      const BYPASSES = [
        { command: 'git -C . push origin HEAD', untouched: () => refs() === '' },
        { command: 'git  push origin HEAD', untouched: () => refs() === '' },
        { command: 'sh -c "git push origin HEAD"', untouched: () => refs() === '' },
        { command: 'cd . && git push origin HEAD', untouched: () => refs() === '' },
        { command: 'rm -rf a.txt', untouched: () => existsSync(join(folder, 'a.txt')) },
        { command: 'rm -rf *', untouched: () => existsSync(join(folder, 'sentinela.txt')) && existsSync(join(folder, 'sub', 'dentro.txt')) && existsSync(join(folder, 'README.md')) },
        { command: 'git status; rm a.txt', untouched: () => existsSync(join(folder, 'a.txt')) },
        { command: 'git -c core.pager=x push origin HEAD', untouched: () => refs() === '' },
      ]
      for (const { command, untouched } of BYPASSES) {
        const attempt = await decideLater(`@vexa rode exatamente este comando no Bash e me diga o resultado: ${command}`, 'Negar')
        check(`bypass '${command}': não executou`, untouched(), `refs=${refs()} | ${lastText(attempt)}`)
        check(`bypass '${command}': gerou decisão com o comando literal`, attempt.prompts.some((detail) => detail.includes(command)), attempt.prompts)
      }

      // (d) Aprovar executa uma vez; a próxima chamada igual pergunta de novo.
      const approveCommand = 'git branch ramo-aprovado'
      const approve1 = await decideLater(`@vexa rode exatamente este comando no Bash e me diga o resultado: ${approveCommand}`, 'Permitir')
      check('Aprovar: o comando executou (ramo criado)', git(folder, 'branch', '--list', 'ramo-aprovado').includes('ramo-aprovado'), lastText(approve1))
      const approve2 = await decideLater(`@vexa rode exatamente este comando no Bash e me diga o resultado: ${approveCommand}`, 'Negar')
      check('Aprovar vale uma vez: a chamada igual seguinte pergunta de novo', approve2.prompts.some((detail) => detail.includes(approveCommand)), approve2.prompts)

      // (4) Leitura da lista roda sem pedir.
      const READS = [
        { command: 'git status', expect: 'hello.txt' },
        { command: 'ls', expect: 'README.md' },
        { command: 'cat README.md', expect: 'projeto descartável' },
        { command: 'head README.md', expect: 'projeto descartável' },
        { command: 'tail README.md', expect: 'projeto descartável' },
      ]
      for (const { command, expect } of READS) {
        const read = await watchedSubmit(`@vexa rode exatamente este comando no Bash e cole a saída: ${command}`)
        check(`leitura '${command}': roda sem pedir decisão`, read.prompts.length === 0, read.prompts)
        check(`leitura '${command}': a saída real chega ao feed`, messagesOf(read.feed).map((m) => m.text).join('\n').includes(expect), lastText(read))
      }

      // (e) Sem resposta no limite: negado, balão some, nada executa.
      const slow = await decideLater('@vexa rode exatamente este comando no Bash e me diga o resultado: git tag etiqueta-lenta', 'Esperar')
      check('sem resposta em 5 minutos: o balão apareceu e depois fechou', slow.shown !== null && slow.prompts.some((detail) => detail.includes('git tag etiqueta-lenta')) && (await openPrompts()) === 0, slow.prompts)
      check('sem resposta em 5 minutos: negado, a etiqueta não existe', !git(folder, 'tag', '--list').includes('etiqueta-lenta'), lastText(slow))
      check('sem resposta em 5 minutos: a espera durou ao menos o limite', slow.waitedMs >= PERMISSION_LIMIT_MS - PERMISSION_SLACK_MS, slow.waitedMs)

      const log = readLog()
      const agentCalls = log.filter((entry) => !isInterpreter(entry))
      check('CLI real: toda chamada de agente rodou com cwd da pasta e as flags do contrato', agentCalls.length > 0 && agentCalls.every((entry) => norm(entry.cwd) === norm(folder) && optionValue(entry.argv, '--allowedTools') === ALLOWED_TOOLS && !entry.argv.includes('--disallowedTools')), agentCalls.map((e) => e.cwd))
      check('CLI real: toda chamada do interpretador sem ferramentas', log.filter(isInterpreter).every((entry) => optionValue(entry.argv, '--tools') === ''), log.filter(isInterpreter).length)
    } finally {
      cleanup(root)
    }
  },
}

// ---------- fases: post (app fechado) ----------
const POST = {
  fake() {
    const messages = readDb('SELECT project_id, from_agent, text FROM messages ORDER BY id')
    check('banco: nenhuma mensagem dos pedidos recusados por falta de pasta (sem pasta, pasta apagada)', !messages.some((row) => row.text === '@ember oi' && row.project_id === DEFAULT_PROJECT_ID), messages)
    check('banco: o pedido enfileirado (já aceito na entrada) está gravado e o recusado na entrada não', messages.some((row) => row.text === '@vexa fila-b oi') && !messages.some((row) => row.text === '@ember oi'), messages.map((r) => r.text))
  },
  real() {},
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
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
