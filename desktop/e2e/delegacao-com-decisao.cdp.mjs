// E2E: o líder delega e abre uma decisão na mesma resposta (como a triagem do Ember). Uso (via delegacao-com-decisao-rodar.sh):
// node e2e/delegacao-com-decisao.cdp.mjs <pre|run|post|report|restore> <fase>
// Formas de falha cobertas: a delegação some quando a decisão é aberta (o ajudante nunca recebe o pedido) e a decisão some
// quando a delegação é aceita.
import { mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio, DELEGATE_BRIEF } from './orq-aceite-comum.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2edecdeleg'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-delegacao-com-decisao'
const HELPER_WAIT_MS = 30000
const DECISION_TITLE = 'Modo de execução?'
const DECISION_OPTIONS = ['Seguir com o time', 'Ponta a ponta']
const FOLDER_NAME = 'vokia-e2e-decdeleg'
const ACTIVE_MODEL = 'claude-haiku-5-5'
const PROJECT_SYMBOL = 'folder'
const HELPER_REQUEST = 'responda mapa pronto'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-delegacao-com-decisao.md',
  title: 'Delegação e decisão na mesma resposta',
  scriptName: 'delegacao-com-decisao.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/delegacao-com-decisao-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const apoio = createApoio({ cdp, fakeDir: process.env.FAKE_CLAUDE_DIR, folderName: FOLDER_NAME })
const tool = (name, args) => [name, args]
const script = (...calls) => `ferramentas ${JSON.stringify(calls)}`
const decisionsTitled = async () => (await apoio.events()).filter((event) => event.type === 'decision' && event.title === DECISION_TITLE)

async function setupProject() {
  const folder = join(tmpdir(), FOLDER_NAME)
  mkdirSync(folder, { recursive: true })
  const created = await apoio.ok('create_project', { input: { name: FOLDER_NAME, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  await apoio.ok('select_project', { id: created.id })
  await apoio.ok('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  const snapshot = await apoio.ok('get_orchestration', { projectId: created.id })
  const agents = (await apoio.ok('list_agents')).agents
  const leader = snapshot.settings.leaderAgent
  const helper = agents.find((agent) => agent.id === 'vexa') ?? agents.find((agent) => agent.id !== leader && agent.id !== 'ember' && agent.id !== 'advisor')
  return { projectId: created.id, leader, leaderName: agents.find((agent) => agent.id === leader)?.name, helperName: helper?.name }
}

async function run() {
  const { projectId, leader, leaderName, helperName } = await setupProject()
  check('preparo: projeto com líder e um ajudante', Boolean(leaderName && helperName), { leaderName, helperName })

  await apoio.sendAndWait(projectId, leader, script(
    tool('delegate', { agent: helperName, task: HELPER_REQUEST, ...DELEGATE_BRIEF }),
    tool('request_decision', { kind: 'escolha', title: DECISION_TITLE, options: DECISION_OPTIONS }),
  ))
  const helperCalls = () => apoio.agentCalls().filter((call) => apoio.isAgent(call, helperName) && call.message.includes(HELPER_REQUEST))
  const delivered = await waitUntil(async () => (helperCalls().length > 0 ? helperCalls() : null), HELPER_WAIT_MS)
  check('delegação + decisão: o ajudante recebeu o pedido mesmo com a decisão aberta na mesma resposta', delivered !== null, { calls: apoio.agentCalls().map((call) => ({ role: call.role.slice(0, 40), reply: call.reply?.slice(0, 200) })), errors: (await apoio.events()).filter((event) => event.type === 'error') })
  const opened = await decisionsTitled()
  check('delegação + decisão: a decisão chegou ao usuário com as opções do agente', opened.length === 1 && JSON.stringify(opened[0].options) === JSON.stringify(DECISION_OPTIONS), opened)
}

async function main() {
  if (COMMAND === 'report') return kit.report()
  if (COMMAND === 'restore' || COMMAND === 'post') return
  if (COMMAND === 'pre') {
    resetDataDir()
    apoio.prepareFake()
    return
  }
  try {
    await cdp.connect()
    await cdp.waitForAppMount()
    await apoio.installEventCapture()
    await run()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
