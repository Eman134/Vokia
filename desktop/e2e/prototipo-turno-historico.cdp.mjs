// E2E: o agente edita o protótipo por ferramenta MCP dentro de turnos reais, e o histórico mostra o pedido e a resposta
// de cada turno. Uso (via prototipo-turno-historico-rodar.sh): node e2e/prototipo-turno-historico.cdp.mjs <pre|run|post|report|restore> <fase>
// Formas de falha cobertas: a versão sem a conversa do turno (ou com a de outra fala, adivinhada pelo horário), e dois
// turnos seguidos do mesmo agente fundidos num snapshot só, com a conversa do segundo perdida.
import { mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio } from './orq-aceite-comum.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eprototurno'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-prototipo-turno-historico'
const FOLDER_NAME = 'vokia-e2e-prototurno'
const ACTIVE_MODEL = 'claude-haiku-5-5'
const PROJECT_SYMBOL = 'folder'
const PATCH_TOOL = 'app:prototype_patch_frame'
const SKELETON = '<!DOCTYPE html><html><body><main><h1>Antes</h1></main></body></html>'
const FIRST_EDIT = { find: 'Antes', html: 'Depois' }
const SECOND_EDIT = { find: 'Depois', html: 'Final' }
const HISTORY_WAIT_MS = 15000

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-prototipo-turno-historico.md',
  title: 'Histórico do protótipo com a conversa de cada turno',
  scriptName: 'prototipo-turno-historico.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/prototipo-turno-historico-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const apoio = createApoio({ cdp, fakeDir: process.env.FAKE_CLAUDE_DIR, folderName: FOLDER_NAME })

const patchScript = (docId, edit) =>
  `ferramentas ${JSON.stringify([[PATCH_TOOL, { id: docId, frameId: 'frame-main', operations: [{ op: 'replace', ...edit }] }]])}`

async function setup() {
  const folder = join(tmpdir(), FOLDER_NAME)
  mkdirSync(folder, { recursive: true })
  const created = await apoio.ok('create_project', { input: { name: FOLDER_NAME, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  await apoio.ok('select_project', { id: created.id })
  await apoio.ok('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  const leader = (await apoio.ok('get_orchestration', { projectId: created.id })).settings.leaderAgent
  const doc = await apoio.ok('create_artifact', { projectId: created.id, document: { kind: 'prototipo', title: 'Tela', body: SKELETON } })
  return { projectId: created.id, leader, docId: doc.id }
}

// Turno real do líder: o pedido vai pelo chat e a resposta é a mensagem que ele publica para o usuário.
async function agentTurn(projectId, leader, script) {
  const { from } = await apoio.sendAndWait(projectId, leader, script)
  const replies = (await apoio.events()).slice(from).filter((event) => event.type === 'message' && event.from === leader && event.to === 'user')
  return replies.at(-1)?.text ?? null
}

async function agentSnapshots(projectId, docId, leader) {
  const versions = await apoio.ok('list_artifact_versions', { projectId, id: docId })
  return versions.filter((version) => version.author === leader).map((version) => version.id)
}

async function run() {
  const { projectId, leader, docId } = await setup()
  const firstScript = patchScript(docId, FIRST_EDIT)
  const firstReply = await agentTurn(projectId, leader, firstScript)
  const secondScript = patchScript(docId, SECOND_EDIT)
  const secondReply = await agentTurn(projectId, leader, secondScript)
  const body = JSON.parse((await apoio.ok('get_artifact', { projectId, id: docId })).body)
  check('preparo: os dois turnos do agente gravaram no protótipo pela ferramenta', JSON.stringify(body).includes(SECOND_EDIT.html), { firstReply, secondReply })

  const snapshots = await agentSnapshots(projectId, docId, leader)
  check('cada turno do agente abre o próprio ponto de restauração', snapshots.length === 2, snapshots)
  const turns = await waitUntil(async () => {
    const listed = await apoio.ok('prototype_turns', { projectId, id: docId })
    return listed.length === 2 ? listed : null
  }, HISTORY_WAIT_MS)
  const turnOf = (versionId) => turns?.find((turn) => turn.versionId === versionId)
  const [second, first] = snapshots.map(turnOf)
  check('o primeiro turno guarda o pedido e a resposta dele', Boolean(first?.prompt?.includes(FIRST_EDIT.html) && !first.prompt.includes(SECOND_EDIT.html) && first.response && firstReply?.includes(first.response)), { first, firstReply })
  check('o segundo turno guarda o pedido e a resposta dele', Boolean(second?.prompt?.includes(SECOND_EDIT.html) && second.response && secondReply?.includes(second.response)), { second, secondReply })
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
