// E2E do worktree por item (OR-11/WT-T). Uso (via worktree-item-rodar.sh): node e2e/worktree-item.cdp.mjs <pre|run|post|report|restore> <fase>
// App Tauri real com o CLI falso e banco isolado. Um repositório git temporário vira projeto com worktreePolicy "sempre";
// dois agentes falsos recebem, ao mesmo tempo, pedidos de itens diferentes para criar o MESMO arquivo com conteúdos diferentes.
// Prova = efeito fora do retorno do comando: cwd de cada processo (log do CLI falso), arquivos em disco, `git worktree list`,
// branches e o estado do repositório principal (HEAD, status e conteúdo), que não pode mudar.
//
// Formas de falha cobertas: dois itens dividindo a mesma pasta (um sobrescreve o outro), agente rodando na pasta principal
// com a política "sempre", worktree do item recriado a cada pedido (perde o trabalho), pedido sem item indo para worktree,
// política "nunca" criando worktree.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2ewtitem'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-worktree-item'
const DATA_DIR = process.env.PERSIST_DATA_DIR
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')
const CONFIG_FILE = join(FAKE_DIR ?? '', 'fake-config.json')
const REPO_DIR = join(tmpdir(), 'vokia-e2e-worktree-item', 'repo')
const INTERPRETER_PREFIX = 'You extract a task definition'
const STEP_TIMEOUT_MS = 60000
const PROJECT_NAME = 'Projeto worktree por item'
const PROJECT_SYMBOL = 'folder'
const SHARED_FILE = 'shared.txt'
const ORIGINAL = 'original\n'
const ITEM_A = 'ITEM-A'
const ITEM_B = 'ITEM-B'
const WORKTREE_BRANCH_PREFIX = 'vokia/'
const LEADER_AGENTS = ['ember', 'axiom']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-worktree-item.md',
  title: 'Worktree por item (OR-11/WT-T)',
  scriptName: 'worktree-item.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/worktree-item-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke, waitForAppMount } = cdp

const norm = (path) => path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()
const jsonLines = (path) => (existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : [])
const agentCalls = () => jsonLines(LOG_FILE).filter((entry) => entry.pid !== undefined && !entry.role.startsWith(INTERPRETER_PREFIX))
const callsOf = (agentName, text) => agentCalls().filter((entry) => entry.role.startsWith(`You are ${agentName},`) && entry.message.includes(text))

function git(cwd, ...args) {
  const result = spawnSync('git', args, { cwd, encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} falhou: ${result.stderr}`)
  return result.stdout.trim()
}

function makeRepo() {
  rmSync(join(REPO_DIR, '..'), { recursive: true, force: true })
  mkdirSync(REPO_DIR, { recursive: true })
  git(REPO_DIR, 'init', '-b', 'main')
  git(REPO_DIR, 'config', 'core.autocrlf', 'false')
  writeFileSync(join(REPO_DIR, SHARED_FILE), ORIGINAL)
  git(REPO_DIR, 'add', '.')
  git(REPO_DIR, '-c', 'user.name=E2E', '-c', 'user.email=e2e@example.com', '-c', 'commit.gpgsign=false', 'commit', '-m', 'base')
}

const mainState = () => ({
  head: git(REPO_DIR, 'rev-parse', 'HEAD'),
  branch: git(REPO_DIR, 'branch', '--show-current'),
  status: git(REPO_DIR, 'status', '--porcelain'),
  content: readFileSync(join(REPO_DIR, SHARED_FILE), 'utf8'),
})

const ok = async (command, args) => {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

async function installEventCapture() {
  await evaluate(`(() => {
    window.__ev = []
    const handler = window.__TAURI_INTERNALS__.transformCallback((event) => window.__ev.push(event.payload))
    return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: 'vokia://event', target: { kind: 'Any' }, handler })
  })()`)
}

const events = () => evaluate('window.__ev.slice()')

// Envia o pedido e espera a resposta final do agente ao usuário no projeto.
async function ask(projectId, agent, text, itemId = null) {
  const from = (await events()).length
  const sent = await invoke('send_request', { text, to: agent, projectId, runId: null, itemId })
  if (sent.err !== undefined) throw new Error(`send_request falhou: ${JSON.stringify(sent.err)}`)
  const reply = await waitUntil(async () => {
    const found = (await events()).slice(from).filter((event) => event.type === 'message' && event.from === agent && event.to === 'user' && event.projectId === projectId)
    return found.at(-1)?.text ?? null
  }, STEP_TIMEOUT_MS)
  return reply
}

const setPolicy = async (projectId, worktreePolicy) => {
  const snapshot = await ok('get_orchestration', { projectId })
  await ok('save_orchestration_settings', { projectId, settings: { ...snapshot.settings, worktreePolicy } })
}

async function run() {
  makeRepo()
  const before = mainState()
  const created = await ok('create_project', { input: { name: PROJECT_NAME, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: REPO_DIR } } })
  const projectId = created.id
  await ok('select_project', { id: projectId })
  const agents = (await ok('list_agents')).agents
  const first = agents.find((agent) => agent.id === 'vexa')
  const second = agents.find((agent) => !LEADER_AGENTS.includes(agent.id) && agent.id !== first.id)
  const worktreesRoot = join(DATA_DIR, 'worktrees', String(projectId))
  const pathOf = (item) => join(worktreesRoot, item)
  check('preparo: projeto é um repositório git real e há dois agentes de trabalho distintos', before.branch === 'main' && before.status === '' && second !== undefined, { before, second })

  await setPolicy(projectId, 'sempre')
  const [replyA, replyB] = await Promise.all([
    ask(projectId, first.id, `crie ${SHARED_FILE} com conteudo-A`, ITEM_A),
    ask(projectId, second.id, `crie ${SHARED_FILE} com conteudo-B`, ITEM_B),
  ])
  check('os dois agentes responderam ao pedido (fluxo concluído nos dois itens)', replyA !== null && replyB !== null, { replyA, replyB })

  const callA = callsOf(first.name, 'conteudo-A').at(-1)
  const callB = callsOf(second.name, 'conteudo-B').at(-1)
  check('cada agente rodou na pasta do seu item, em worktrees/<projeto>/<item>', callA !== undefined && callB !== undefined && norm(callA.cwd) === norm(pathOf(ITEM_A)) && norm(callB.cwd) === norm(pathOf(ITEM_B)), { a: callA?.cwd, b: callB?.cwd })
  check('nenhum dos dois rodou na pasta principal do projeto', callA !== undefined && callB !== undefined && norm(callA.cwd) !== norm(REPO_DIR) && norm(callB.cwd) !== norm(REPO_DIR))

  const fileA = join(pathOf(ITEM_A), SHARED_FILE)
  const fileB = join(pathOf(ITEM_B), SHARED_FILE)
  check('o mesmo nome de arquivo existe nos dois worktrees, cada um com o conteúdo do seu agente', existsSync(fileA) && existsSync(fileB) && readFileSync(fileA, 'utf8') === 'conteudo-A' && readFileSync(fileB, 'utf8') === 'conteudo-B', { a: existsSync(fileA) && readFileSync(fileA, 'utf8'), b: existsSync(fileB) && readFileSync(fileB, 'utf8') })

  const after = mainState()
  check('o repositório principal não mudou: mesmo HEAD, mesma branch, status limpo e arquivo original', JSON.stringify(after) === JSON.stringify({ ...before, content: ORIGINAL }) && after.content === ORIGINAL, { before, after })

  const listed = git(REPO_DIR, 'worktree', 'list', '--porcelain')
  const branches = git(REPO_DIR, 'branch', '--format=%(refname:short)').split('\n').sort()
  check('git worktree list mostra os dois worktrees e as branches vokia/<item> existem', listed.toLowerCase().includes(norm(pathOf(ITEM_A))) && listed.toLowerCase().includes(norm(pathOf(ITEM_B))) && JSON.stringify(branches) === JSON.stringify(['main', `${WORKTREE_BRANCH_PREFIX}${ITEM_A}`, `${WORKTREE_BRANCH_PREFIX}${ITEM_B}`]), { listed, branches })
  check('cada worktree está na branch do seu item', git(pathOf(ITEM_A), 'branch', '--show-current') === `${WORKTREE_BRANCH_PREFIX}${ITEM_A}` && git(pathOf(ITEM_B), 'branch', '--show-current') === `${WORKTREE_BRANCH_PREFIX}${ITEM_B}`)

  await ask(projectId, first.id, 'o que eu disse?', ITEM_A)
  const reuse = callsOf(first.name, 'o que eu disse?').at(-1)
  check('segundo pedido do mesmo item reaproveita o worktree com o trabalho anterior intacto', reuse !== undefined && norm(reuse.cwd) === norm(pathOf(ITEM_A)) && readFileSync(fileA, 'utf8') === 'conteudo-A', reuse?.cwd)

  await ask(projectId, first.id, `crie outro.txt com conteudo-B2`, ITEM_B)
  const switched = callsOf(first.name, 'conteudo-B2').at(-1)
  check('o mesmo agente, ao trocar do ITEM-A para o ITEM-B, passa a rodar no worktree do ITEM-B (não na sessão do item anterior)', switched !== undefined && norm(switched.cwd) === norm(pathOf(ITEM_B)) && existsSync(join(pathOf(ITEM_B), 'outro.txt')) && !existsSync(join(pathOf(ITEM_A), 'outro.txt')), { cwd: switched?.cwd, inB: existsSync(join(pathOf(ITEM_B), 'outro.txt')), inA: existsSync(join(pathOf(ITEM_A), 'outro.txt')) })

  await ask(projectId, first.id, 'pedido sem item')
  const noItem = callsOf(first.name, 'pedido sem item').at(-1)
  check('pedido sem item roda na pasta do projeto mesmo com a política "sempre"', noItem !== undefined && norm(noItem.cwd) === norm(REPO_DIR), noItem?.cwd)

  await setPolicy(projectId, 'nunca')
  await ask(projectId, first.id, 'pedido com item e politica nunca', 'ITEM-C')
  const never = callsOf(first.name, 'politica nunca').at(-1)
  check('política "nunca": pedido com item roda na pasta do projeto e nenhum worktree novo é criado', never !== undefined && norm(never.cwd) === norm(REPO_DIR) && !existsSync(pathOf('ITEM-C')), never?.cwd)

  const final = mainState()
  check('ao fim, o repositório principal continua idêntico ao do início', final.head === before.head && final.branch === before.branch && final.status === '' && final.content === ORIGINAL, { before, final })
}

async function main() {
  if (COMMAND === 'report') return kit.report()
  if (COMMAND === 'restore' || COMMAND === 'post') return
  if (COMMAND === 'pre') {
    resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    writeFileSync(CONFIG_FILE, JSON.stringify({}))
    return
  }
  try {
    await cdp.connect()
    await waitForAppMount()
    await installEventCapture()
    await run()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
