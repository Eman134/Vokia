// E2E: o agente pergunta várias coisas no texto em vez de abrir decisão. Uso (via decisao-curta-rodar.sh):
// node e2e/decisao-curta.cdp.mjs <pre|run|post|report|restore> <fase>
// Formas de falha cobertas: a decisão com a resposta inteira no detalhe (e markdown no título), o agente sem nova rodada
// para refazer no formato, a recusa repetida sem fim quando ele insiste, e a decisão que ele abre na nova rodada perdida.
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio } from './orq-aceite-comum.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2edeccurta'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-decisao-curta'
const FOLDER_NAME = 'vokia-e2e-deccurta'
const ACTIVE_MODEL = 'claude-haiku-5-5'
const PROJECT_SYMBOL = 'folder'
const TITLE = 'Triagem T1'
const TRIAGE = [
  `**${TITLE}**`,
  '',
  'Gravei o plano como proposto no card. O inventário abaixo vem só de leitura de código.',
  '',
  '**Riscos e decisões para você**',
  '',
  '- **Cobertura:** `handlers` e `registry` não têm testes.',
  '- **Documentação:** `docs/core.md` está desatualizado. Proponho atualizar junto do lote 4. Você aprova?',
  '- **Ferramentas:** posso usar `jscpd` só pela linha de comando, sem mexer no `package.json`?',
  '- **Meta numérica:** o critério hoje é "menor que a baseline". Quer fixar um percentual?',
].join('\n')
const TOOL_ROUND = { kind: 'pergunta', title: TITLE, detail: 'Plano gravado no card.', questions: [
  { title: 'Atualizo a documentação junto do lote 4?', options: ['Sim', 'Não'] },
  { title: 'Quer fixar um percentual de redução?' },
] }
const REJECTED_MARK = 'request_decision'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-decisao-curta.md',
  title: 'Decisão curta e nova rodada para o agente seguir o formato',
  scriptName: 'decisao-curta.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/decisao-curta-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const fakeDir = process.env.FAKE_CLAUDE_DIR
const apoio = createApoio({ cdp, fakeDir, folderName: FOLDER_NAME })

function scriptAgent(replies) {
  apoio.prepareFake()
  writeFileSync(join(fakeDir, 'fake-config.json'), JSON.stringify({ script: replies }))
}

async function setupProject(suffix) {
  const folder = join(tmpdir(), `${FOLDER_NAME}-${suffix}`)
  mkdirSync(folder, { recursive: true })
  const created = await apoio.ok('create_project', { input: { name: `${FOLDER_NAME}-${suffix}`, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  await apoio.ok('select_project', { id: created.id })
  await apoio.ok('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  const leader = (await apoio.ok('get_orchestration', { projectId: created.id })).settings.leaderAgent
  return { projectId: created.id, leader }
}

async function decisionsAfter(from, projectId) {
  return (await apoio.events()).slice(from).filter((event) => event.type === 'decision' && event.projectId === projectId)
}

// O agente segue o formato na nova rodada: a decisão aberta é a dele, pela ferramenta, com as perguntas separadas.
async function agentFollowsFormat() {
  const { projectId, leader } = await setupProject('segue')
  scriptAgent([TRIAGE, `ferramentas ${JSON.stringify([['request_decision', TOOL_ROUND]])}`])
  const { from } = await apoio.sendAndWait(projectId, leader, 'faça a triagem do T1')
  const calls = apoio.agentCalls()
  check('nova rodada: o agente recebe a recusa com o formato do request_decision', calls.length === 2 && calls[1].message.includes(REJECTED_MARK), calls.map((call) => ({ message: call.message.slice(-400), reply: call.reply?.slice(0, 120) })))
  const opened = await decisionsAfter(from, projectId)
  check('nova rodada: abre só a decisão do agente, com título curto e as perguntas separadas', opened.length === 1 && opened[0].title === TITLE && opened[0].questions?.length === 2 && JSON.stringify(opened[0].questions[0].options) === JSON.stringify(['Sim', 'Não']), opened)
}

// O agente insiste no texto: a recusa não se repete e o app monta a rodada curta a partir das perguntas.
async function agentInsists() {
  const { projectId, leader } = await setupProject('insiste')
  scriptAgent([TRIAGE, TRIAGE, TRIAGE])
  const { from } = await apoio.sendAndWait(projectId, leader, 'faça a triagem do T1')
  const calls = apoio.agentCalls()
  check('insistência: só uma nova rodada, sem recusa sem fim', calls.length === 2, calls.map((call) => call.reply?.slice(0, 80)))
  const opened = await decisionsAfter(from, projectId)
  const decision = opened[0]
  const titles = decision?.questions?.map((question) => question.title) ?? []
  check('insistência: a decisão tem título sem markdown e não copia a resposta inteira', opened.length === 1 && decision.title === TITLE && !decision.detail.includes('inventário'), decision)
  check('insistência: cada pergunta do texto vira um item da rodada, com o rótulo da linha', titles.length === 3 && titles[0] === 'Documentação: Proponho atualizar junto do lote 4. Você aprova?' && titles[2].startsWith('Meta numérica:'), titles)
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
    await agentFollowsFormat()
    await agentInsists()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
