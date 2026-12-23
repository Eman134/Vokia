// E2E da Etapa MC-2: marca de canal no backend. Uso (via canal-marca-rodar.sh): node e2e/canal-marca.cdp.mjs <pre|run|report> <fase>
// App Tauri real com o CLI falso. send_request e load_history são chamados direto por invoke: a UI que escolhe o canal é a MC-3.
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-canal-marca'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-mc2'
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAKE_CONFIG = join(FAKE_DIR, 'fake-config.json')
const FAKE_LOG = join(FAKE_DIR, 'fake-log.jsonl')
const PROJECT_SYMBOL = 'folder'
const CHANNEL_NOTE_PREFIX = 'Message sent in channel #'
const FRONT_NOTE = `${CHANNEL_NOTE_PREFIX}front (members: Vexa, Kairo).`
const IDLE_WAIT_MS = 2500
const DELAY_MS = 2500
const DELEGATION_SCRIPT = ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-canal-marca.md',
  title: 'Etapa MC-2 · Marca de canal no backend',
  scriptName: 'canal-marca.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/canal-marca-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { invoke, waitForAppMount } = cdp

const resetFake = (config = {}) => {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(FAKE_LOG, '')
  writeFileSync(FAKE_CONFIG, JSON.stringify(config))
}
const fakeLog = () => readFileSync(FAKE_LOG, 'utf8').trim().split('\n').filter(Boolean).map((line) => JSON.parse(line))
const agentCalls = () => fakeLog().filter((entry) => entry.role.startsWith('Você é'))
const expectOk = (result, what) => {
  if (result.err !== undefined) throw new Error(`${what} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

async function newProject(name) {
  const root = mkdtempSync(join(tmpdir(), `vokia-e2e-mc2-${name}-`))
  const created = expectOk(await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: root } } }), 'create_project')
  return created.id
}

const newChannel = async (projectId, name, members) => expectOk(await invoke('create_channel', { projectId, name, members }), 'create_channel').id
const history = async (projectId) => expectOk(await invoke('load_history', { projectId }), 'load_history').filter((entry) => entry.type === 'message')
const sendRequest = (projectId, text, to, channelId) => invoke('send_request', { projectId, text, to, channelId })
const channelOf = (entry) => entry.channelId ?? null
const betweenAgents = (entry) => entry.from !== 'user' && entry.to !== 'user'

const RUN = {
  async marca() {
    const projectId = await newProject('Projeto MC2')
    const otherProject = await newProject('Outro MC2')
    expectOk(await invoke('select_project', { id: projectId }), 'select_project')
    const front = await newChannel(projectId, 'front', ['vexa', 'kairo'])

    // (1) canal válido: usuário e resposta ao usuário levam a marca, e voltam do banco com ela
    resetFake()
    const sent = expectOk(await sendRequest(projectId, 'bom dia', 'vexa', front), 'send_request')
    const reloaded = await history(projectId)
    check('1: pedido com canal válido termina sem falha', sent !== 'Failed', sent)
    check('1: mensagem do usuário e resposta do Vexa voltam do histórico com o channelId do canal', reloaded.length === 2 && reloaded.every((entry) => channelOf(entry) === front), reloaded)
    const noted = agentCalls().filter((call) => call.message.includes(FRONT_NOTE))
    check('1: o agente recebe a nota "Message sent in channel #front (members: Vexa, Kairo)." uma única vez', noted.length === 1 && noted[0].message.split(FRONT_NOTE).length === 2, agentCalls().map((call) => call.message))
    check('1: a nota não entra no texto gravado da mensagem do usuário', reloaded[0].text === 'bom dia', reloaded[0].text)

    // (2) delegação: só o que envolve o usuário leva a marca
    resetFake({ script: DELEGATION_SCRIPT })
    expectOk(await invoke('clear_conversation', { projectId }), 'clear_conversation')
    expectOk(await sendRequest(projectId, 'peça ao vexa um resumo', 'ember', front), 'send_request delegação')
    const delegated = await history(projectId)
    const withUser = delegated.filter((entry) => !betweenAgents(entry))
    const among = delegated.filter(betweenAgents)
    check('2: o pedido gerou conversa entre agentes e com o usuário', among.length > 0 && withUser.length > 1, delegated.map((entry) => `${entry.from}>${entry.to}`))
    check('2: toda mensagem do usuário ou ao usuário tem o channelId', withUser.every((entry) => channelOf(entry) === front), withUser)
    check('2: toda mensagem entre agentes do fluxo de canal tem o channelId', among.every((entry) => channelOf(entry) === front), among)

    // (3) canal de outro projeto e canal excluído: o pedido roda, sem nota e com respostas sem marca
    const foreign = await newChannel(otherProject, 'alheio', ['vexa', 'kairo'])
    const removed = await newChannel(projectId, 'removido', ['vexa', 'kairo'])
    expectOk(await invoke('delete_channel', { projectId, id: removed }), 'delete_channel')
    for (const [label, channelId] of [['de outro projeto', foreign], ['excluído', removed]]) {
      resetFake()
      expectOk(await invoke('clear_conversation', { projectId }), 'clear_conversation')
      const outcome = expectOk(await sendRequest(projectId, `pedido ${label}`, 'vexa', channelId), 'send_request canal inválido')
      const rows = await history(projectId)
      const reply = rows.find((entry) => entry.from === 'vexa' && entry.to === 'user')
      check(`3: canal ${label}: o pedido roda sem falha e o Vexa responde`, outcome !== 'Failed' && reply !== undefined, { outcome, rows })
      check(`3: canal ${label}: a resposta ao usuário sai sem channelId`, reply !== undefined && channelOf(reply) === null, reply)
      check(`3: canal ${label}: o agente não recebe nota de canal`, agentCalls().every((call) => !call.message.includes(CHANNEL_NOTE_PREFIX)), agentCalls().map((call) => call.message))
    }

    // (4) sem canal: o pedido chega ao agente sem nota e sem marca
    resetFake()
    expectOk(await invoke('clear_conversation', { projectId }), 'clear_conversation')
    expectOk(await sendRequest(projectId, 'sem canal nenhum', 'vexa', null), 'send_request sem canal')
    const plain = await history(projectId)
    check('4: sem canal nenhuma mensagem tem channelId e o agente não recebe nota', plain.length === 2 && plain.every((entry) => channelOf(entry) === null) && agentCalls().every((call) => !call.message.includes(CHANNEL_NOTE_PREFIX)), plain)

    // (5) fila: o segundo pedido mantém o canal próprio, não o do anterior
    const back = await newChannel(projectId, 'back', ['ember', 'vexa'])
    resetFake({ delayMs: DELAY_MS })
    expectOk(await invoke('clear_conversation', { projectId }), 'clear_conversation')
    const both = await Promise.all([sendRequest(projectId, 'primeiro no front', 'vexa', front), sleep(IDLE_WAIT_MS / 5).then(() => sendRequest(projectId, 'segundo no back', 'vexa', back))])
    expectOk(both[0], 'primeiro pedido')
    expectOk(both[1], 'segundo pedido')
    await sleep(IDLE_WAIT_MS)
    const queued = await history(projectId)
    const textsByChannel = queued.map((entry) => `${entry.from}>${entry.to}:${channelOf(entry)}:${entry.text.slice(0, 18)}`)
    const first = queued.filter((entry) => entry.text.includes('primeiro no front') || (entry.from === 'vexa' && entry.text.includes('primeiro no front')))
    const second = queued.filter((entry) => entry.text.includes('segundo no back'))
    check('5: cada pedido fica com o próprio canal (front e back), sem vazar do anterior', first.length > 0 && second.length > 0 && first.every((entry) => channelOf(entry) === front) && second.every((entry) => channelOf(entry) === back), textsByChannel)
    const secondReply = queued.findLast((entry) => entry.from === 'vexa' && entry.to === 'user')
    check('5: a resposta do segundo pedido (que esperou na fila) sai com o canal do segundo, "back"', secondReply !== undefined && channelOf(secondReply) === back, textsByChannel)
  },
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

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
