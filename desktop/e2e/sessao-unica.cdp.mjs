// E2E da sessão única por (projeto, agente) (8c). Uso (via sessao-unica-rodar.sh): node e2e/sessao-unica.cdp.mjs <pre|run|post|report|restore> <fase>
// Fases: sessoes, permissoes, limite, reabrir1, reabrir2, sair. Prova = efeito fora do retorno do comando:
// BD (agent_sessions, messages, permission_approvals), LOG do CLI falso (pid, session_id, resume, cwd, início/fim),
// PROC (tasklist), DISCO (arquivos criados pelo fake) e EVENTOS do app. Esperas sempre por condição.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const GROUP = process.env.SESSAO_GRUPO ?? PHASE
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-sessao-unica'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2esessao'
const FOLDERS_ROOT = join(tmpdir(), 'vokia-e2e-sessao')
const STATE_FILE = join(OUT_DIR, 'estado-fases.json')
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')
const SESSIONS_LOG_FILE = join(FAKE_DIR ?? '', 'fake-sessions.jsonl')
const CONFIG_FILE = join(FAKE_DIR ?? '', 'fake-config.json')
const INTERPRETER_PREFIX = 'You extract a task definition'
const REAL_CLI = Boolean(process.env.FAKE_CLAUDE_REAL)
const STEP_TIMEOUT_MS = REAL_CLI ? 600000 : 60000
const DEAD_TIMEOUT_MS = 20000
const SETTLE_MS = 1000
const MAX_LIVE_SESSIONS = 16
const PROJECT_SYMBOL = 'folder'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: `e2e/RESULTADO-sessao-unica-${GROUP}.md`,
  checksName: `checks-${GROUP}.jsonl`,
  title: `Sessão única por projeto e agente · grupo ${GROUP}`,
  scriptName: 'sessao-unica.cdp.mjs',
  runCommand: `cd desktop && bash e2e/sessao-unica-rodar.sh ${GROUP}`,
})
const { check, resetDataDir, readDb } = kit

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, waitForAppMount } = cdp

const norm = (path) => path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()
const jsonLines = (path) => (existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : [])
const agentCalls = () => jsonLines(LOG_FILE).filter((entry) => entry.pid !== undefined && !entry.role.startsWith(INTERPRETER_PREFIX))
const spawns = () => jsonLines(SESSIONS_LOG_FILE).filter((entry) => entry.ev === 'spawn')
const sessionRows = () => readDb('SELECT project_id, agent, session_id, updated_at FROM agent_sessions ORDER BY project_id, agent')
// A coluna agent guarda o id minúsculo (db.rs, save_agent_session: key.agent.as_str()); os testes passam o nome de exibição.
const rowOf = (projectId, agent) => sessionRows().find((row) => row.project_id === projectId && row.agent === agent.toLowerCase())
const agentLabel = (agent) => agent[0].toUpperCase() + agent.slice(1)
const callsOf = (session) => agentCalls().filter((entry) => entry.session_id === session)
const nodePidsOf = (session) => [...new Set(callsOf(session).map((entry) => entry.pid))]
const lastPidOf = (session) => spawns().filter((entry) => entry.session_id === session).at(-1)?.pid
const sleepBriefly = () => sleep(SETTLE_MS)

const isAlive = (pid) => spawnSync('tasklist', ['/FI', `PID eq ${pid}`, '/NH', '/FO', 'CSV'], { encoding: 'utf8' }).stdout.includes(`"${pid}"`)
const killTree = (pid) => spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { encoding: 'utf8' })
const waitDead = (pid) => waitUntil(() => !isAlive(pid), DEAD_TIMEOUT_MS)

const events = () => evaluate('window.__ev.slice()')
const mark = async () => (await events()).length
const sinceMark = async (from) => (await events()).slice(from)
const errorsSince = async (from) => (await sinceMark(from)).filter((event) => event.type === 'error').map((event) => event.message)
const permissionsSince = async (from) => (await sinceMark(from)).filter((event) => event.type === 'permission')

function writeFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(CONFIG_FILE, JSON.stringify(config))
}

function resetFake() {
  rmSync(FAKE_DIR, { recursive: true, force: true })
  writeFake({})
}

function loadState() {
  return existsSync(STATE_FILE) ? JSON.parse(readFileSync(STATE_FILE, 'utf8')) : {}
}

function saveState(patch) {
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(STATE_FILE, JSON.stringify({ ...loadState(), ...patch }, null, 2))
}

function note(text) {
  mkdirSync(OUT_DIR, { recursive: true })
  const path = join(OUT_DIR, 'notas-finais.md')
  writeFileSync(path, `${existsSync(path) ? readFileSync(path, 'utf8') : ''}- ${text}\n`)
}

function createFolders(names) {
  rmSync(FOLDERS_ROOT, { recursive: true, force: true })
  return Object.fromEntries(
    names.map((name) => {
      const folder = join(FOLDERS_ROOT, name)
      mkdirSync(folder, { recursive: true })
      return [name, folder]
    }),
  )
}

async function createProject(name, folder) {
  const input = { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } }
  const created = await invoke('create_project', { input })
  if (created.err !== undefined) throw new Error(`create_project ${name} falhou: ${JSON.stringify(created.err)}`)
  return created.ok.id
}

async function installEventCapture() {
  await evaluate(`(() => {
    window.__ev = []
    const handler = window.__TAURI_INTERNALS__.transformCallback((event) => window.__ev.push(event.payload))
    return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: 'vokia://event', target: { kind: 'Any' }, handler })
  })()`)
}

async function boot() {
  await cdp.connect()
  await waitForAppMount()
  await installEventCapture()
}

const requestOf = (projectId, agent, text) => invoke('send_request', { text, to: agent, projectId })

// Envia e espera o fluxo terminar; devolve o texto da última mensagem do agente ao usuário no projeto.
async function ask(projectId, agent, text) {
  const from = await mark()
  const sent = await requestOf(projectId, agent, text)
  if (sent.err !== undefined) throw new Error(`send_request falhou: ${JSON.stringify(sent.err)}`)
  const reply = await waitUntil(async () => lastReply(await sinceMark(from), projectId, agent), STEP_TIMEOUT_MS)
  return { reply, from }
}

const lastReply = (list, projectId, agent) =>
  list.filter((event) => event.type === 'message' && event.from === agent && event.to === 'user' && event.projectId === projectId).at(-1)?.text ?? null

async function answerPermission(id, allow) {
  const answered = await invoke('answer_permission', { id, allow })
  if (answered.err !== undefined) throw new Error(`answer_permission falhou: ${JSON.stringify(answered.err)}`)
}

// Envia um pedido que dispara permissão, decide quando o cartão chega e devolve { reply, permissions }.
async function askWithDecision(projectId, agent, text, allow) {
  const from = await mark()
  const done = requestOf(projectId, agent, text)
  const card = await waitUntil(async () => (await permissionsSince(from)).at(0) ?? null, STEP_TIMEOUT_MS)
  if (card !== null) await answerPermission(card.id, allow)
  await done
  const reply = await waitUntil(async () => lastReply(await sinceMark(from), projectId, agent), STEP_TIMEOUT_MS)
  return { reply, cards: await permissionsSince(from), from }
}

// Pedido que não deve gerar cartão: devolve a resposta e os cartões vistos (esperado: nenhum).
async function askNoCard(projectId, agent, text) {
  const { reply, from } = await ask(projectId, agent, text)
  return { reply, cards: await permissionsSince(from) }
}

const thinkingSince = (from, projectId, agent) =>
  waitUntil(async () => (await sinceMark(from)).some((event) => event.type === 'agent-state' && event.agent === agent && event.projectId === projectId && event.state === 'thinking'), STEP_TIMEOUT_MS)

const ranLines = (folder, command) => {
  const file = join(folder, `ran-${command.toLowerCase().replace(/[^a-z0-9]+/g, '_')}.txt`)
  return existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean).length : 0
}

async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project ${id} falhou: ${JSON.stringify(selected.err)}`)
}

const setupProjects = async () => {
  const folders = JSON.parse(readFileSync(join(OUT_DIR, 'pastas.json'), 'utf8'))
  const ids = {}
  for (const [name, folder] of Object.entries(folders)) ids[name] = await createProject(`Projeto ${name}`, folder)
  saveState({ ids, folders })
  return { ids, folders }
}

async function phaseSessoes() {
  const { ids, folders } = await setupProjects()
  const [A, B] = [ids.A, ids.B]
  await selectProject(A)

  check('F-a1 controle: antes de qualquer mensagem não há linha em agent_sessions', sessionRows().length === 0, sessionRows())
  const first = await ask(A, 'vexa', 'lembre: banana')
  const rowAd = rowOf(A, 'Vexa')
  const sessionAd = agentCalls().find((entry) => entry.role.startsWith('You are Vexa'))?.session_id
  check('F-a1 a 1ª mensagem grava a linha (A,Vexa) com o session_id do LOG', rowAd !== undefined && rowAd.session_id === sessionAd && sessionAd?.startsWith('fake-'), { rowAd, sessionAd, reply: first.reply })
  const spawnsAd = spawns().filter((entry) => entry.session_id === sessionAd)
  check('F-a1 LOG mostra 1 spawn sem --resume para a sessão', spawnsAd.length === 1 && spawnsAd[0].resume === null, spawnsAd)

  await ask(A, 'vexa', 'o que eu disse?')
  await ask(A, 'vexa', 'lembre: manga')
  const callsAd = callsOf(sessionAd)
  check('F-b1 3 mensagens a (A,Vexa): 1 pid e 1 session_id, 1 spawn', callsAd.length === 3 && new Set(callsAd.map((entry) => entry.pid)).size === 1 && spawns().filter((entry) => entry.session_id === sessionAd).length === 1, callsAd.map((entry) => [entry.pid, entry.session_id]))
  check('F-b1 updated_at avança com as mensagens', rowOf(A, 'Vexa').updated_at > rowAd.updated_at, [rowAd.updated_at, rowOf(A, 'Vexa').updated_at])
  const updatedBefore = rowOf(A, 'Vexa').updated_at

  await ask(A, 'ember', 'lembre: abacaxi')
  const answerBd = (await ask(B, 'vexa', 'o que eu disse?')).reply
  const rows = sessionRows()
  check('F-a2 3 mensagens a chaves distintas: 3 linhas e 3 session_ids distintos', rows.length === 3 && new Set(rows.map((row) => row.session_id)).size === 3, rows)
  check('F-a2 controle: mensagens a (A,Ember) e (B,Vexa) não mexem em (A,Vexa)', rowOf(A, 'Vexa').updated_at === updatedBefore && rowOf(A, 'Vexa').session_id === sessionAd, rowOf(A, 'Vexa'))
  check('F-c1 (B,Vexa) não vê o banana de (A,Vexa)', answerBd === 'Você disse: nada', answerBd)
  check('F-c1 (A,Ember) não vê o banana de (A,Vexa)', (await ask(A, 'ember', 'o que eu disse?')).reply === 'Você disse: abacaxi')
  check('F-c1 controle: (A,Vexa) lembra banana e manga', (await ask(A, 'vexa', 'o que eu disse?')).reply === 'Você disse: banana, manga')
  check('F-a2 controle: 2+ mensagens a (A,Vexa) continuam em 1 linha', sessionRows().filter((row) => row.project_id === A && row.agent === 'vexa').length === 1)

  await ask(A, 'vexa', 'crie a.txt com oi')
  const aFile = join(folders.A, 'a.txt')
  check('F-c2/F-k1 a.txt existe na pasta de A com o conteúdo pedido', existsSync(aFile) && readFileSync(aFile, 'utf8') === 'oi')
  check('F-c2 controle: a.txt não existe na pasta de B', !existsSync(join(folders.B, 'a.txt')))
  const vexa = agentCalls().filter((entry) => entry.role.startsWith('You are Vexa'))
  check('F-c2 cada processo roda no cwd do seu projeto (LOG.cwd)', vexa.every((entry) => norm(entry.cwd) === norm(entry.session_id === sessionAd ? folders.A : folders.B)), vexa.map((entry) => [entry.session_id, entry.cwd]))

  const delegation = await ask(A, 'ember', 'peça ao Vexa: o que eu disse?')
  const delegationCalls = agentCalls().filter((entry) => entry.message.includes('o que eu disse?') && entry.role.startsWith('You are Vexa') && entry.session_id === sessionAd)
  check('F-d1 o pedido delegado chega à sessão (A,Vexa), no cwd de A', delegationCalls.length >= 2 && norm(delegationCalls.at(-1).cwd) === norm(folders.A), delegationCalls.map((entry) => entry.session_id))
  const emberCalls = callsOf(rowOf(A, 'Ember').session_id)
  const afterVexa = emberCalls.find((entry) => entry.message.includes('Vexa respondeu: Você disse: banana, manga'))
  check('F-d2 o prompt seguinte de Ember carrega a resposta de Vexa', afterVexa !== undefined, emberCalls.map((entry) => entry.message))
  check('F-d2 a resposta final de Ember cita o fato dito só por Vexa', delegation.reply === 'Vexa informou: Você disse: banana, manga', delegation.reply)
  const opening = emberCalls.findLast((entry) => entry.message.includes('peça ao Vexa'))
  check('F-b2 a 1ª chamada da mensagem usa o opening e a 2ª o follow_up', opening !== undefined && afterVexa !== undefined && !afterVexa.message.includes('Conversa recente:'), { opening: opening?.message, followUp: afterVexa?.message })
  const delegated = readDb(`SELECT from_agent, to_agent, text, project_id FROM messages WHERE project_id = ${A} AND text LIKE '%Vexa informou%'`)
  check('F-k2 mensagem final salva com project_id de A e remetente Ember', delegated.length === 1 && delegated[0].from_agent === 'ember' && delegated[0].to_agent === 'user', delegated)
  const inB = await ask(B, 'ember', 'peça ao Vexa: o que eu disse?')
  check('F-d1 controle: em B a delegação usa (B,Vexa) e o fato de A não aparece', inB.reply === 'Vexa informou: Você disse: nada' && !agentCalls().filter((entry) => norm(entry.cwd) === norm(folders.B)).some((entry) => entry.message.includes('banana')), inB.reply)
  check('F-k2 controle: nenhuma mensagem de B cita banana', readDb(`SELECT text FROM messages WHERE project_id = ${B}`).every((row) => !row.text.includes('banana')))

  const parallelFrom = await mark()
  const [bothA, bothB] = await Promise.all([ask(A, 'vexa', 'demore 3s ALFA'), ask(B, 'vexa', 'demore 3s BETA')])
  check('F-j2 cada token volta ao projeto certo', bothA.reply === 'Demorei 3s ALFA' && bothB.reply === 'Demorei 3s BETA', [bothA.reply, bothB.reply])
  const parallelMessages = (await sinceMark(parallelFrom)).filter((event) => event.type === 'message' && event.from === 'vexa')
  check('F-j2 nenhum evento de A cita BETA nem de B cita ALFA', parallelMessages.every((event) => (event.projectId === A ? !event.text.includes('BETA') : !event.text.includes('ALFA'))), parallelMessages)
  const callAlfa = agentCalls().find((entry) => entry.reply === 'Demorei 3s ALFA')
  const callBeta = agentCalls().find((entry) => entry.reply === 'Demorei 3s BETA')
  check('F-j1 controle: (A,Vexa) e (B,Vexa) rodam em paralelo (intervalos se sobrepõem)', callAlfa.start < callBeta.end && callBeta.start < callAlfa.end, [callAlfa.start, callAlfa.end, callBeta.start, callBeta.end])

  const fromQueue = await mark()
  const slow = requestOf(A, 'vexa', 'demore 3s UM')
  await thinkingSince(fromQueue, A, 'vexa')
  const queued = await requestOf(A, 'vexa', 'demore 1s DOIS')
  await slow
  const queuedReply = await waitUntil(async () => (await sinceMark(fromQueue)).find((event) => event.type === 'message' && event.text === 'Demorei 1s DOIS') ?? null, STEP_TIMEOUT_MS)
  const callUm = agentCalls().find((entry) => entry.reply === 'Demorei 3s UM')
  const callDois = agentCalls().find((entry) => entry.reply === 'Demorei 1s DOIS')
  check('F-j1 duas mensagens juntas a (A,Vexa): não se sobrepõem, ordem preservada, mesmo pid', queued.err === undefined && queuedReply !== null && callUm !== undefined && callDois !== undefined && callDois.start >= callUm.end && callUm.pid === callDois.pid, { um: callUm && [callUm.start, callUm.end], dois: callDois && [callDois.start, callDois.end] })

  const fromDelegations = await mark()
  const [delegatedA, delegatedB] = await Promise.all([ask(A, 'ember', 'peça ao Vexa: lembre: ALFA2'), ask(B, 'ember', 'peça ao Vexa: lembre: BETA2')])
  const promptsOfA = agentCalls().filter((entry) => norm(entry.cwd) === norm(folders.A)).map((entry) => entry.message)
  const promptsOfB = agentCalls().filter((entry) => norm(entry.cwd) === norm(folders.B)).map((entry) => entry.message)
  check('F-d3 delegações simultâneas: nenhum prompt de A cita BETA2 e nenhum de B cita ALFA2', !promptsOfA.some((text) => text.includes('BETA2')) && !promptsOfB.some((text) => text.includes('ALFA2')) && delegatedA.reply === 'Vexa informou: Anotado: ALFA2' && delegatedB.reply === 'Vexa informou: Anotado: BETA2', [delegatedA.reply, delegatedB.reply])
  check('F-d3 controle: cada projeto recebeu o próprio token', promptsOfA.some((text) => text.includes('ALFA2')) && promptsOfB.some((text) => text.includes('BETA2')), fromDelegations)

  const errorsBefore = await errorsSince(0)
  check('F-f3 controle: até aqui nenhum erro no feed', errorsBefore.length === 0, errorsBefore)
  const sessionAi = rowOf(A, 'Ember').session_id
  const fromKill = await mark()
  const killed = requestOf(A, 'ember', 'demore 5s KILL')
  await thinkingSince(fromKill, A, 'ember')
  await sleepBriefly()
  const victim = lastPidOf(sessionAi)
  killTree(victim)
  await killed
  const killErrors = await errorsSince(fromKill)
  const spawnsAfterKill = spawns().filter((entry) => entry.session_id === sessionAi)
  const killReply = lastReply(await sinceMark(fromKill), A, 'ember')
  check('F-f3 processo morto no meio da resposta: erro específico no feed, sem reabrir nem reenviar', killErrors.length === 1 && killErrors[0].length > 0 && killReply === null && spawnsAfterKill.at(-1).pid === victim && !agentCalls().some((entry) => entry.message.includes('KILL')), { killErrors, killReply, spawns: spawnsAfterKill.length })
  const afterKill = await ask(A, 'ember', 'o que eu disse?')
  const resumed = spawns().filter((entry) => entry.session_id === sessionAi).at(-1)
  check('F-f3 a mensagem seguinte reabre com --resume do id da linha e responde com o contexto', resumed.resume === sessionAi && resumed.pid !== victim && afterKill.reply === 'Você disse: abacaxi', { resumed: resumed.resume, reply: afterKill.reply })

  const fromRun = await mark()
  const running = requestOf(A, 'ember', 'rode git tag k')
  const runCard = await waitUntil(async () => (await permissionsSince(fromRun)).at(0) ?? null, STEP_TIMEOUT_MS)
  const runVictim = lastPidOf(sessionAi)
  killTree(runVictim)
  await sleepBriefly()
  await invoke('answer_permission', { id: runCard.id, allow: true })
  await running
  const runEvents = await sinceMark(fromRun)
  check('F-f3 morte com permissão pendente: erro no feed, um único cartão (sem reenvio) e o comando não é executado nem repetido', runEvents.filter((event) => event.type === 'error').length === 1 && runEvents.filter((event) => event.type === 'permission').length === 1 && ranLines(folders.A, 'git tag k') === 0 && spawns().filter((entry) => entry.session_id === sessionAi).at(-1).pid === runVictim, runEvents.map((event) => event.type))
  await ask(A, 'ember', 'o que eu disse?')

  const selectedBad = await invoke('select_project', { id: 999999 })
  const livePids = [sessionAd, sessionAi].map((session) => lastPidOf(session))
  check('F-m2 select_project inexistente: erro e nada fecha', selectedBad.err !== undefined && livePids.every(isAlive), { selectedBad, livePids })
  const rowsBefore = sessionRows()
  const bSessions = [rowOf(B, 'Vexa').session_id, rowOf(B, 'Ember').session_id]
  const bPids = bSessions.map((session) => lastPidOf(session))
  await selectProject(A)
  await sleepBriefly()
  check('F-h1 controle: selecionar o mesmo projeto não mata nada', [...livePids, ...bPids].every(isAlive), [...livePids, ...bPids])

  await selectProject(B)
  const closedIdle = await Promise.all(livePids.map(waitDead))
  const exitsIdle = jsonLines(SESSIONS_LOG_FILE).filter((entry) => entry.ev === 'exit' && livePids.includes(entry.pid))
  check('F-h1 selecionar B (nada em voo) encerra os processos ociosos de A', closedIdle.every((dead) => dead === true) && exitsIdle.length === 2, { closedIdle, exitsIdle })
  check('F-h1 os processos de B seguem vivos e as linhas de A permanecem', bPids.every(isAlive) && sessionRows().length === rowsBefore.length, { bPids, rows: sessionRows().length })

  await selectProject(A)
  const returned = await ask(A, 'vexa', 'o que eu disse?')
  const reopened = spawns().filter((entry) => entry.session_id === sessionAd).at(-1)
  check('F-b1 voltar a A reabre (A,Vexa) com --resume do id gravado e o contexto volta', reopened.resume === sessionAd && returned.reply === 'Você disse: banana, manga, ALFA2', { reopened, reply: returned.reply })
  check('F-h1 voltar a A não usou o id de B', !spawns().some((entry) => entry.resume !== null && bSessions.includes(entry.resume) && norm(entry.cwd) === norm(folders.A)))
  await ask(A, 'ember', 'o que eu disse?')

  const emberPid = lastPidOf(sessionAi)
  const vexaPid = lastPidOf(sessionAd)
  const fromFlight = await mark()
  const flying = ask(A, 'vexa', 'demore 6s VOO')
  await thinkingSince(fromFlight, A, 'vexa')
  await selectProject(B)
  await sleepBriefly()
  check('F-h2 mensagem em voo em A: o processo em uso segue vivo logo após a troca', isAlive(vexaPid), vexaPid)
  const flown = await flying
  check('F-h2 a resposta em voo chega', flown.reply === 'Demorei 6s VOO', flown.reply)
  const callFlight = agentCalls().find((entry) => entry.reply === 'Demorei 6s VOO')
  await Promise.all([vexaPid, emberPid].map(waitDead))
  const exits = jsonLines(SESSIONS_LOG_FILE).filter((entry) => entry.ev === 'exit' && [vexaPid, emberPid].includes(entry.pid)).slice(-2)
  check('F-h2 o processo só fecha depois do fim da resposta (exit >= LOG.fim)', exits.length === 2 && exits.every((entry) => entry.t >= callFlight.end), { end: callFlight.end, exits })
  note('F-h2 observado: com mensagem em voo no projeto, TODAS as sessões do projeto (inclusive a ociosa de outro agente) fecham só depois do fim da mensagem (ExchangeSessions::acquire segura os locks do projeto).')
}

async function phasePermissoes() {
  const { ids, folders } = await setupProjects()
  const [A, B] = [ids.A, ids.B]
  await selectProject(A)
  const cmd = 'git tag x'
  const first = await askWithDecision(A, 'vexa', `rode ${cmd}`, true)
  check('F-g1 Permitir o comando em (A,Vexa): cartão com o comando literal e efeito no disco', first.cards.length === 1 && first.cards[0].detail === cmd && first.cards[0].tool === 'Bash' && first.cards[0].projectId === A && first.reply === `Executei: ${cmd}` && ranLines(folders.A, cmd) === 1, { cards: first.cards, reply: first.reply })
  const again = await askNoCard(A, 'vexa', `rode ${cmd}`)
  check('F-g1 repetir o MESMO comando: nenhum cartão novo e o efeito aparece', again.cards.length === 0 && again.reply === `Executei: ${cmd}` && ranLines(folders.A, cmd) === 2, { cards: again.cards, lines: ranLines(folders.A, cmd) })
  const spaced = await askWithDecision(A, 'vexa', 'rode git tag  x', true)
  check('F-g1 controle: comando com espaço extra pergunta de novo', spaced.cards.length === 1 && spaced.cards[0].detail === 'git tag  x', spaced.cards)
  const denied = await askWithDecision(A, 'vexa', 'rode git tag n', false)
  check('F-g1 controle: Negar não executa (nenhum arquivo) e responde Negado', denied.reply === 'Negado: git tag n' && ranLines(folders.A, 'git tag n') === 0, denied.reply)
  const deniedAgain = await askWithDecision(A, 'vexa', 'rode git tag n', true)
  check('F-g1 controle: depois de Negar, o 2º pedido pergunta de novo', deniedAgain.cards.length === 1 && ranLines(folders.A, 'git tag n') === 1, deniedAgain.cards)

  const approvals = readDb('SELECT project_id, tool, command, approved_count FROM permission_approvals ORDER BY command')
  const countOf = (projectId, command) => approvals.find((row) => row.project_id === projectId && row.command === command)?.approved_count
  check('B-3 contador: Permitir soma 1 por comando literal (auto-concessão não soma); Negar não soma', countOf(A, cmd) === 1 && countOf(A, 'git tag  x') === 1 && countOf(A, 'git tag n') === 1, approvals)
  const ghost = await invoke('answer_permission', { id: 'inexistente-1', allow: true })
  check('B-6 resposta a pedido que não existe devolve Ok e não soma no BD', ghost.err === undefined && readDb('SELECT SUM(approved_count) AS total FROM permission_approvals')[0].total === 3, ghost)

  const inB = await askWithDecision(B, 'vexa', `rode ${cmd}`, true)
  check('F-g2 a mesma aprovação não vale em (B,Vexa)', inB.cards.length === 1 && inB.cards[0].projectId === B && ranLines(folders.B, cmd) === 1, inB.cards)
  check('B-3 o mesmo comando em outro projeto é linha separada', readDb(`SELECT approved_count FROM permission_approvals WHERE project_id = ${B} AND command = '${cmd}'`)[0]?.approved_count === 1)
  const inEmber = await askWithDecision(A, 'ember', `rode ${cmd}`, true)
  check('F-g2 a mesma aprovação não vale em (A,Ember)', inEmber.cards.length === 1 && inEmber.cards[0].agent === 'ember', inEmber.cards)
  const control = await askNoCard(A, 'vexa', `rode ${cmd}`)
  check('F-g2 controle: em (A,Vexa) segue sem cartão', control.cards.length === 0, control.cards)

  const vexaPid = lastPidOf(rowOf(A, 'Vexa').session_id)
  await selectProject(B)
  check('F-g3 fechar a sessão (A→B): o processo de A morre', (await waitDead(vexaPid)) === true, vexaPid)
  await selectProject(A)
  const afterClose = await askWithDecision(A, 'vexa', `rode ${cmd}`, true)
  check('F-g3 depois de fechar a sessão volta a perguntar', afterClose.cards.length === 1, afterClose.cards)
  const stillGranted = await askNoCard(A, 'vexa', `rode ${cmd}`)
  check('F-g3 controle: sem fechar, segue sem perguntar', stillGranted.cards.length === 0)

  const fromPending = await mark()
  const pending = requestOf(A, 'vexa', 'rode git tag p')
  const pendingCard = await waitUntil(async () => (await permissionsSince(fromPending)).at(0) ?? null, STEP_TIMEOUT_MS)
  await selectProject(B)
  const closedByClose = await waitUntil(async () => (await sinceMark(fromPending)).some((event) => event.type === 'permission-closed' && event.id === pendingCard.id), DEAD_TIMEOUT_MS)
  check('F-g5 permissão pendente quando a sessão fecha: negada e cartão encerrado sem resposta do usuário', closedByClose === true, { card: pendingCard, note: 'nenhum permission-closed em 20 s após selecionar outro projeto' })
  await pending
  const pendingEvents = await sinceMark(fromPending)
  check('F-g5 o pedido pendente termina negado: resposta Negado e comando não executado', lastReply(pendingEvents, A, 'vexa') === 'Negado: git tag p' && ranLines(folders.A, 'git tag p') === 0, lastReply(pendingEvents, A, 'vexa'))
  await selectProject(A)

  const once = await invoke('set_setting', { key: 'permission_grant', value: 'once' })
  const onceFirst = await askWithDecision(A, 'vexa', 'rode git tag q', true)
  const onceSecond = await askWithDecision(A, 'vexa', 'rode git tag q', true)
  check('F-g4 permission_grant=once: cada ocorrência pergunta (vale na próxima pergunta, sem reiniciar)', once.err === undefined && onceFirst.cards.length === 1 && onceSecond.cards.length === 1, [onceFirst.cards, onceSecond.cards])
  const invalid = await invoke('set_setting', { key: 'permission_grant', value: 'sempre' })
  const settings = await invoke('get_settings')
  check('F-g4 valor inválido é rejeitado e mantém o anterior', invalid.err !== undefined && settings.ok.permission_grant === 'once', { invalid, settings })
}

async function phaseLimite() {
  const names = Array.from({ length: 9 }, (_, index) => `P${index + 1}`)
  const folders = JSON.parse(readFileSync(join(OUT_DIR, 'pastas.json'), 'utf8'))
  const ids = {}
  for (const name of names) ids[name] = await createProject(`Projeto ${name}`, folders[name])
  const keys = names.flatMap((name) => ['vexa', 'ember'].map((agent) => ({ projectId: ids[name], agent })))
  const sessionOf = (key) => rowOf(key.projectId, agentLabel(key.agent))?.session_id
  const pidOf = (key) => lastPidOf(sessionOf(key))
  for (const [index, key] of keys.slice(0, MAX_LIVE_SESSIONS).entries()) await ask(key.projectId, key.agent, `lembre: k${index}`)
  const live = keys.slice(0, MAX_LIVE_SESSIONS).map(pidOf)
  check(`F-i1 controle: com ${MAX_LIVE_SESSIONS} chaves nenhuma fecha`, live.length === MAX_LIVE_SESSIONS && live.every(isAlive), live)
  await ask(keys[16].projectId, keys[16].agent, 'lembre: k16')
  check('F-i1 a 17ª chave fecha a ociosa menos recente (a 1ª)', (await waitDead(live[0])) === true, live[0])
  const remaining = live.slice(1)
  check('F-i1 as outras 15 e a nova seguem vivas', remaining.every(isAlive) && isAlive(pidOf(keys[16])), remaining)

  const fromBusy = await mark()
  const busy = ask(keys[1].projectId, keys[1].agent, 'demore 8s OCUPADA')
  await thinkingSince(fromBusy, keys[1].projectId, keys[1].agent)
  await ask(keys[17].projectId, keys[17].agent, 'lembre: k17')
  const victim = live[2]
  check('F-i2 a sessão em uso (a mais antiga) não é derrubada: a próxima ociosa mais antiga fecha, com a resposta ainda em voo', (await waitDead(victim)) === true && isAlive(live[1]) && !agentCalls().some((entry) => entry.reply === 'Demorei 8s OCUPADA'), { victim, busy: live[1] })
  const busyReply = await busy
  check('F-i2 a sessão em uso termina a resposta', busyReply.reply === 'Demorei 8s OCUPADA', busyReply.reply)
  const reopenedReply = (await ask(keys[0].projectId, keys[0].agent, 'o que eu disse?')).reply
  const resumedFirst = spawns().filter((entry) => entry.session_id === sessionOf(keys[0])).at(-1)
  check('F-i1 a chave fechada reabre com --resume e mantém o contexto', resumedFirst.resume === sessionOf(keys[0]) && reopenedReply === 'Você disse: k0', { resumedFirst: resumedFirst.resume, reopenedReply })
}

async function phaseReabrir1() {
  const { ids } = await setupProjects()
  await selectProject(ids.A)
  await ask(ids.A, 'vexa', 'lembre: banana')
  await ask(ids.A, 'vexa', 'lembre: manga')
  await ask(ids.B, 'vexa', 'lembre: pera')
  await ask(ids.C, 'vexa', 'lembre: caju')
  await askWithDecision(ids.A, 'vexa', 'rode git tag x', true)
  const granted = await askNoCard(ids.A, 'vexa', 'rode git tag x')
  check('F-g3 preparo: dentro da sessão o comando aprovado não pergunta', granted.cards.length === 0)
  const set = await invoke('set_setting', { key: 'permission_grant', value: 'once' })
  check('F-g4 preparo: permission_grant=once gravada', set.err === undefined)
  check('F-e1 preparo: linhas de agent_sessions gravadas', sessionRows().length === 3, sessionRows())
}

async function phaseReabrir2() {
  const { ids, folders } = loadState()
  const [A, B, C] = [ids.A, ids.B, ids.C]
  const rowA = rowOf(A, 'Vexa')
  const oldB = rowOf(B, 'Vexa').session_id
  const startSpawns = spawns().length
  await selectProject(A)
  const errorsFrom = await mark()

  const settings = await invoke('get_settings')
  check('F-g4 permission_grant=once persiste ao reabrir o app', settings.ok.permission_grant === 'once', settings.ok)
  const invalid = await invoke('set_setting', { key: 'permission_grant', value: 'qualquer' })
  check('F-g4 valor inválido segue rejeitado e mantém once', invalid.err !== undefined && (await invoke('get_settings')).ok.permission_grant === 'once')
  await invoke('set_setting', { key: 'permission_grant', value: 'session' })

  const recalled = await ask(A, 'vexa', 'o que eu disse?')
  const spawnsA = spawns().slice(startSpawns).filter((entry) => norm(entry.cwd) === norm(folders.A))
  check('F-e1 reabrir: (A,Vexa) abre com --resume do id da linha e a RESPOSTA traz banana e manga', spawnsA.length === 1 && spawnsA[0].resume === rowA.session_id && recalled.reply === 'Você disse: banana, manga', { spawnsA, reply: recalled.reply })
  const control = await ask(C, 'vexa', 'o que eu disse?')
  const spawnsC = spawns().slice(startSpawns).filter((entry) => norm(entry.cwd) === norm(folders.C))
  check('F-e1 controle: sem a linha (apagada com o app fechado) não há --resume e a resposta não tem caju', spawnsC.length === 1 && spawnsC[0].resume === null && control.reply === 'Você disse: nada', { spawnsC, reply: control.reply })
  check('F-f1 controle: com id válido há UMA chamada com resume, sem retry', spawnsA.length === 1 && !jsonLines(SESSIONS_LOG_FILE).slice(startSpawns).some((entry) => entry.ev === 'resume-rejected' && entry.resume === rowA.session_id))

  const recovered = await ask(B, 'vexa', 'o que eu disse?')
  const events2 = jsonLines(SESSIONS_LOG_FILE)
  const rejected = events2.filter((entry) => entry.ev === 'resume-rejected' && entry.resume === 'invalido-1')
  const spawnsB = spawns().slice(startSpawns).filter((entry) => norm(entry.cwd) === norm(folders.B))
  const rowB = rowOf(B, 'Vexa')
  check('F-f1 id inválido: tentativa com --resume invalido-1 e em seguida chamada SEM resume, resposta chega', rejected.length === 1 && spawnsB.length === 1 && spawnsB[0].resume === null && recovered.reply.startsWith('Você disse:'), { rejected, spawnsB, reply: recovered.reply })
  check('F-f1 a linha passa a ter id novo (diferente de invalido-1) e o feed não tem Error', rowB.session_id !== 'invalido-1' && rowB.session_id !== oldB && (await errorsSince(errorsFrom)).length === 0, { rowB, errors: await errorsSince(errorsFrom) })

  writeFake({ resumeFail: 'always' })
  const pidA = lastPidOf(rowA.session_id)
  await selectProject(B)
  await waitDead(pidA)
  await selectProject(A)
  const spawnsBefore = spawns().length
  const looped = await ask(A, 'vexa', 'o que eu disse?')
  const newSpawns = spawns().slice(spawnsBefore)
  const rejectedAll = jsonLines(SESSIONS_LOG_FILE).filter((entry) => entry.ev === 'resume-rejected' && entry.injected === true)
  check('F-f2 rejeição de resume repetida: sem laço (≤3 spawns) e a mensagem responde', newSpawns.length <= 3 && rejectedAll.length >= 1 && typeof looped.reply === 'string' && looped.reply.length > 0, { newSpawns, rejected: rejectedAll.length, reply: looped.reply })
  writeFake({})

  const gate = await askWithDecision(A, 'vexa', 'rode git tag x', true)
  check('F-g3 depois de reabrir o app o comando aprovado volta a perguntar', gate.cards.length === 1, gate.cards)
}

async function phaseIsolamento() {
  const { ids, folders } = await setupProjects()
  const [A, B] = [ids.A, ids.B]
  await selectProject(A)

  const counting = await requestOf(A, 'ember', '@ember conte até 2 alternadamente com o vexa')
  const promptsA = () => agentCalls().filter((entry) => norm(entry.cwd) === norm(folders.A)).map((entry) => entry.message)
  check('F-c3 controle: a tarefa de contagem de A grava a variável no cache de A (prompts de A listam contagem)', counting.err === undefined && promptsA().some((text) => text.includes('contagem')), promptsA().slice(0, 2))
  await ask(B, 'vexa', 'lembre: z')
  const promptsB = agentCalls().filter((entry) => norm(entry.cwd) === norm(folders.B)).map((entry) => entry.message)
  check('F-c3 o cache de A (tarefa, variável e conversa) não aparece nos prompts de B', promptsB.length >= 1 && promptsB.every((text) => !text.includes('contagem') && !text.includes('contar') && !text.includes('conte até')), promptsB)

  const fromBusy = await mark()
  const busy = requestOf(A, 'vexa', 'demore 3s OCUPADO')
  await thinkingSince(fromBusy, A, 'vexa')
  const [sameProject, otherProject] = await Promise.all([ask(A, 'ember', 'lembre: mesmo'), ask(B, 'ember', 'lembre: outro')])
  await busy
  const busyCall = agentCalls().find((entry) => entry.reply === 'Demorei 3s OCUPADO')
  const sameCall = agentCalls().find((entry) => entry.reply === 'Anotado: mesmo')
  const otherCall = agentCalls().find((entry) => entry.reply === 'Anotado: outro')
  check('F-j3 mesmo projeto serializa agentes: (A,Ember) só começa depois do fim de (A,Vexa) e responde (sem travar)', sameProject.reply === 'Anotado: mesmo' && sameCall.start >= busyCall.end, { busy: [busyCall.start, busyCall.end], same: sameCall.start })
  check('F-j3 projetos diferentes não esperam: (B,Ember) roda durante (A,Vexa)', otherProject.reply === 'Anotado: outro' && otherCall.start < busyCall.end, { busy: [busyCall.start, busyCall.end], other: otherCall.start })

  await selectProject(B)
  const closedA = [rowOf(A, 'Vexa').session_id, rowOf(A, 'Ember').session_id].map((session) => lastPidOf(session))
  await Promise.all(closedA.map(waitDead))
  rmSync(folders.A, { recursive: true, force: true })
  const fromGone = await mark()
  const gone = await requestOf(A, 'vexa', 'o que eu disse?')
  const goneErrors = await errorsSince(fromGone)
  const bPids = [rowOf(B, 'Vexa').session_id, rowOf(B, 'Ember').session_id].map((session) => lastPidOf(session))
  check('F-m3 pasta de A apagada: erro específico no feed e nenhum processo novo para A', gone.err === undefined && goneErrors.length === 1 && goneErrors[0].includes('não existe') && !agentCalls().some((entry) => entry.message.includes('o que eu disse?') && norm(entry.cwd) === norm(folders.A)), goneErrors)
  check('F-m3 o app segue e as chaves de B ficam intactas e respondendo', bPids.every(isAlive) && (await ask(B, 'vexa', 'o que eu disse?')).reply === 'Você disse: z', bPids)
  note('F-m3 (variante): com a sessão VIVA a pasta não pode ser apagada no Windows (processo com cwd nela trava a remoção, EPERM, visto em agentes-pasta); o caso cobre a pasta apagada depois do fechamento da sessão.')
}

async function phaseGravacao1() {
  const { ids } = await setupProjects()
  await selectProject(ids.A)
  const first = await ask(ids.A, 'vexa', 'lembre: g1')
  const row = rowOf(ids.A, 'Vexa')
  check('F-a3 controle: gravação OK não emite Error e grava a linha', first.reply === 'Anotado: g1' && row !== undefined && (await errorsSince(0)).length === 0, { row, errors: await errorsSince(0) })
}

async function phaseGravacao2() {
  const { ids } = loadState()
  const A = ids.A
  const before = rowOf(A, 'Vexa')
  await selectProject(A)
  const second = await ask(A, 'vexa', 'lembre: g2')
  const errors = await errorsSince(0)
  check('F-a3 gravar o id falha: a resposta chega e o Error no feed é específico (cita o banco)', second.reply === 'Anotado: g2' && errors.length >= 1 && errors.every((message) => message.includes('bloqueado pelo teste')), { reply: second.reply, errors })
  const third = await ask(A, 'vexa', 'o que eu disse?')
  const calls = agentCalls().filter((entry) => entry.session_id === before.session_id)
  check('F-a3 a sessão segue: mesmo processo, contexto mantido, linha do BD inalterada', third.reply === 'Você disse: g1, g2' && new Set(calls.slice(-2).map((entry) => entry.pid)).size === 1 && rowOf(A, 'Vexa').updated_at === before.updated_at, { reply: third.reply, row: rowOf(A, 'Vexa'), before })
}

// Versão do schema = nº de entradas de MIGRATIONS (src-tauri/src/db.rs:57-182, 11 entradas). v5 é o último antes de agent_sessions (v6).
const SCHEMA_VERSION = 11
const LEGACY_VERSION = 5
const countOf = (sql) => Object.values(readDb(sql)[0])[0]
const schemaState = () => ({
  version: countOf('SELECT MAX(version) FROM schema_version'),
  versions: countOf('SELECT COUNT(*) FROM schema_version'),
  projects: countOf('SELECT COUNT(*) FROM projects'),
  messages: countOf('SELECT COUNT(*) FROM messages'),
  tables: readDb("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY rowid").map((row) => row.name),
})

async function phaseMigracao1() {
  const { ids } = await setupProjects()
  await selectProject(ids.A)
  await ask(ids.A, 'vexa', 'lembre: m1')
  const state = schemaState()
  check(`F-m1 banco novo sobe com todas as migrações (versão ${SCHEMA_VERSION}) e permission_approvals é criada antes de agent_sessions`, state.version === SCHEMA_VERSION && state.versions === SCHEMA_VERSION && state.tables.indexOf('permission_approvals') !== -1 && state.tables.indexOf('permission_approvals') < state.tables.indexOf('agent_sessions'), state)
}

function preMigracao2() {
  const db = new DatabaseSync(kit.dbPath)
  try {
    // Legado v5 (db.rs): desfaz as migrações 6 a 11 — tabelas, índice e colunas que elas criaram.
    db.exec(`
      DROP TABLE agent_sessions;
      DROP TABLE item_plans;
      DROP TABLE backlog_items;
      DROP INDEX projects_one_pinned;
      ALTER TABLE projects DROP COLUMN pinned;
      ALTER TABLE projects DROP COLUMN permission_level;
      DELETE FROM schema_version WHERE version > ${LEGACY_VERSION};
      INSERT INTO permission_approvals(project_id, tool, command, approved_count, last_approved_at) VALUES (1, 'Bash', 'legado', 3, 1);
    `)
  } finally {
    db.close()
  }
  saveState({ legacy: schemaState() })
}

async function phaseMigracao2() {
  const { ids, legacy } = loadState()
  const upgraded = schemaState()
  check(`F-m1 banco da versão anterior (v${LEGACY_VERSION}) sobe: migrações até v${SCHEMA_VERSION} aplicadas, tabelas antigas intactas (projetos, mensagens, aprovação legada)`, legacy.version === LEGACY_VERSION && upgraded.version === SCHEMA_VERSION && upgraded.tables.includes('agent_sessions') && upgraded.projects === legacy.projects && upgraded.messages === legacy.messages && countOf("SELECT approved_count FROM permission_approvals WHERE command = 'legado'") === 3 && sessionRows().length === 0, { legacy, upgraded })
  await selectProject(ids.A)
  await ask(ids.A, 'vexa', 'lembre: m2')
  saveState({ upgradedRow: rowOf(ids.A, 'Vexa'), afterUpgrade: schemaState() })
  check('F-m1 depois da migração a feature grava a sessão', rowOf(ids.A, 'Vexa') !== undefined)
}

async function phaseMigracao3() {
  const { upgradedRow, afterUpgrade } = loadState()
  const again = schemaState()
  check('F-m1 abrir de novo não reaplica migração (versões e linha de agent_sessions iguais)', again.versions === afterUpgrade.versions && again.version === SCHEMA_VERSION && sessionRows().length === 1 && sessionRows()[0].session_id === upgradedRow.session_id, { again, afterUpgrade, rows: sessionRows() })
}

// Com o app fechado: o gatilho faz toda gravação em agent_sessions falhar, sem tocar nas outras tabelas.
function preGravacao2() {
  const db = new DatabaseSync(kit.dbPath)
  try {
    db.exec("CREATE TRIGGER bloqueia_insert BEFORE INSERT ON agent_sessions BEGIN SELECT RAISE(ABORT, 'bloqueado pelo teste'); END; CREATE TRIGGER bloqueia_update BEFORE UPDATE ON agent_sessions BEGIN SELECT RAISE(ABORT, 'bloqueado pelo teste'); END;")
  } finally {
    db.close()
  }
}

async function phaseReal1() {
  const { ids } = await setupProjects()
  await selectProject(ids.A)
  const created = await ask(ids.A, 'vexa', 'crie o arquivo a.txt com o conteúdo oi')
  const file = join(loadState().folders.A, 'a.txt')
  saveState({ createdReply: created.reply })
  check('F-e2 claude real: a.txt existe na pasta do projeto com o conteúdo pedido', existsSync(file) && readFileSync(file, 'utf8').trim() === 'oi', { reply: created.reply, exists: existsSync(file) })
}

async function phaseReal2() {
  const { ids, folders } = loadState()
  await selectProject(ids.A)
  const recalled = await ask(ids.A, 'vexa', 'o que você criou?')
  check('F-e2 claude real, depois de reabrir o app: a resposta cita a.txt (contexto preservado por --resume)', recalled.reply !== null && recalled.reply.includes('a.txt'), recalled.reply)
  const control = await ask(ids.B, 'vexa', 'o que você criou?')
  check('F-e2 controle: em outro projeto (B) a resposta não cita a.txt', control.reply !== null && !control.reply.includes('a.txt') && !existsSync(join(folders.B, 'a.txt')), control.reply)
}

async function phaseSair() {
  const { ids } = await setupProjects()
  await selectProject(ids.A)
  await ask(ids.A, 'vexa', 'lembre: x')
  await ask(ids.A, 'ember', 'lembre: y')
  await ask(ids.B, 'vexa', 'lembre: z')
  const pids = [...new Set(agentCalls().map((entry) => entry.pid))]
  check('F-h3 controle: antes de sair há processos claude vivos (a checagem os enxerga)', pids.length === 3 && pids.every(isAlive), pids)
  saveState({ pidsBeforeExit: pids })
}

function postSair() {
  const { pidsBeforeExit = [] } = loadState()
  note(`F-h3 NÃO EXECUTADO: sair pelo tray (RunEvent::Exit) não é acionável sem automação de UI nativa; Browser.close da webview NÃO encerra o app (ele segue na bandeja) e deixou ${JSON.stringify(pidsBeforeExit)} vivos. O taskkill /T do runner não prova a saída normal.`)
  for (const pid of pidsBeforeExit.filter(isAlive)) killTree(pid)
}

const PHASES = {
  sessoes: { pre: () => preFolders(['A', 'B']), run: phaseSessoes },
  permissoes: { pre: () => preFolders(['A', 'B']), run: phasePermissoes },
  limite: { pre: () => preFolders(Array.from({ length: 9 }, (_, index) => `P${index + 1}`)), run: phaseLimite },
  reabrir1: { pre: () => preFolders(['A', 'B', 'C']), run: phaseReabrir1 },
  reabrir2: { pre: preReabrir2, run: phaseReabrir2 },
  isolamento: { pre: () => preFolders(['A', 'B']), run: phaseIsolamento },
  gravacao1: { pre: () => preFolders(['A']), run: phaseGravacao1 },
  gravacao2: { pre: preGravacao2, run: phaseGravacao2 },
  migracao1: { pre: () => preFolders(['A']), run: phaseMigracao1 },
  migracao2: { pre: preMigracao2, run: phaseMigracao2 },
  migracao3: { pre: () => {}, run: phaseMigracao3 },
  real1: { pre: () => preFolders(['A', 'B'], true), run: phaseReal1 },
  real2: { pre: () => {}, run: phaseReal2 },
  sair: { pre: () => preFolders(['A', 'B']), run: phaseSair, post: postSair },
}

function preFolders(names, git = false) {
  resetDataDir()
  resetFake()
  rmSync(STATE_FILE, { force: true })
  rmSync(join(OUT_DIR, 'notas-finais.md'), { force: true })
  mkdirSync(OUT_DIR, { recursive: true })
  const folders = createFolders(names)
  if (git) for (const folder of Object.values(folders)) spawnSync('git', ['init', '-q'], { cwd: folder })
  writeFileSync(join(OUT_DIR, 'pastas.json'), JSON.stringify(folders))
}

// Com o app fechado: apaga a linha de (C,Vexa) e troca o id de (B,Vexa) por um que o CLI falso desconhece.
function preReabrir2() {
  const db = new DatabaseSync(kit.dbPath)
  try {
    const { ids } = loadState()
    db.prepare("DELETE FROM agent_sessions WHERE project_id = ? AND agent = 'vexa'").run(ids.C)
    db.prepare("UPDATE agent_sessions SET session_id = 'invalido-1' WHERE project_id = ? AND agent = 'vexa'").run(ids.B)
  } finally {
    db.close()
  }
  writeFileSync(join(OUT_DIR, 'pastas.json'), JSON.stringify(loadState().folders))
}

async function main() {
  if (COMMAND === 'report') return kit.report()
  if (COMMAND === 'restore') return
  const phase = PHASES[PHASE]
  if (phase === undefined) throw new Error(`fase desconhecida: ${PHASE}`)
  if (COMMAND === 'pre') return phase.pre()
  if (COMMAND === 'post') return phase.post?.()
  try {
    await boot()
    await phase.run()
  } catch (error) {
    check(`execução da fase ${PHASE} sem exceção`, false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
