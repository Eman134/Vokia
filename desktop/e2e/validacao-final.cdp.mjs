// E2E da OG-15 (validação final). Uso (via validacao-final-rodar.sh): node e2e/validacao-final.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real com o CLI falso e banco isolado. O time, o fluxo (save_team_flow) e os cards nascem pelos comandos reais;
// o CLI falso só responde pelo líder. Cada leitura vem do app: decisões abertas, card no banco (list_backlog) e feed.
//
// Formas de falha cobertas: card que chega ao fim do fluxo sem decisão ou com opções erradas, Concluir que não fecha o card ou não
// grava "usuario", Devolver sem motivo aceito, devolução que não chega ao líder ou deixa a decisão aberta, validação automática que
// não conclui com todos os critérios, não avisa no feed, não devolve com critério faltando, não repete só uma vez e não cai em decisão manual.
import { join } from 'node:path'
import { createCdp, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2evalfinal'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-validacao-final'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR ?? join(OUT_DIR, 'fake')

const TURN_TIMEOUT_MS = 60000
const FLOW_START = '__inicio'
const FLOW_END = '__fim'
const FLOW_NODE_X = 200
const FLOW_NODE_Y = 150
const WORKTREE_NEVER = 'nunca'
const GATEWAY_PARALLEL = 'paralelo'
const GATEWAY_FORK = 'gw-ramos'
const GATEWAY_JOIN = 'gw-juncao'
const FEED_TAIL = 8
const BRANCH_DELAY_MS = 700
const SETTLE_MS = 3000
const SAMPLE_INTERVAL_MS = 50
const JOIN_TEAM_END = 'Junção até o fim'
const JOIN_TEAM_TARGET = 'Junção com destino'
const JOIN_RESULT_PREFIX = 'Resultados dos ramos:'
const TEAM_NAME = 'Validação final'
const VALIDATION_TITLE = 'Validação final'
const CONCLUDE = 'Concluir'
const RETURN = 'Devolver'
const RETURN_MOTIVE = 'Falta cobrir o caso de erro.'
const RETURN_MOTIVE_REQUIRED = 'Informe o motivo da devolução.'
const DECISION_GONE = 'Esta decisão não existe mais.'
const IN_REVIEW = 'In review'
const IN_PROGRESS = 'In progress'
const DONE = 'Done'
const CLOSED_BY_USER = 'usuario'
const CLOSED_BY_AUTOMATIC = 'automatico'
const LEADER_DONE = 'Feito.'
const LEADER_FIXED = 'Ajustei o que faltava.'
const CRITERION_DONE_A = 'Retorna 200 com o corpo esperado'
const CRITERION_DONE_B = 'Registra o log da chamada'
const CRITERION_MISSING = 'Cobre o caso de erro'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-validacao-final.md',
  title: 'Validação final (OG-15)',
  scriptName: 'validacao-final.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/validacao-final-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke, waitForAppMount } = cdp
const fake = fakeCli(FAKE_DIR)

const DECISIONS = STORE('decisions')
const FEED = STORE('feed')

const ok = async (command, args) => {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}
const decisionsOf = (itemId) =>
  evaluate(`${DECISIONS}.pending.filter((decision) => decision.itemId === ${JSON.stringify(itemId)}).map((decision) => ({ id: decision.id, kind: decision.kind, title: decision.title, detail: decision.detail, options: [...decision.options] }))`)
const waitDecision = (itemId) => waitUntil(async () => (await decisionsOf(itemId))[0] ?? null, TURN_TIMEOUT_MS)
const cardOf = async (projectId, itemId) => (await ok('list_backlog', { projectId })).items.find((item) => item.id === itemId)
const waitCard = (projectId, itemId, accept) => waitUntil(async () => {
  const card = await cardOf(projectId, itemId)
  return card && accept(card) ? card : null
}, TURN_TIMEOUT_MS)
const feedTail = () => evaluate(`${FEED}.feed.slice(-${FEED_TAIL}).map((entry) => String(entry.text ?? entry.message ?? entry.type).slice(0, 160))`)
const feedHas = (text) => evaluate(`JSON.stringify(${FEED}.feed).includes(${JSON.stringify(text)})`)

const settings = (leader) => ({
  enforcement: 'on',
  leaderAgent: leader,
  stepMode: 'lotes',
  humanGate: 'nunca',
  maxParallel: 4,
  pairTurnLimit: 8,
  taskTurnLimit: 60,
  worktreePolicy: WORKTREE_NEVER,
})
const flowEdge = (fromNode, toNode, extra) => ({ fromNode, toNode, link: 'fluxo', syncMode: 'sincrona', whenEvent: 'tarefa_concluida', isDefault: false, action: 'delegar', kind: 'implementar', turnLimit: null, curve: 0, ...extra })
const criterion = (id, text, done) => ({ id, text, done })

async function newCard(projectId, title, criteria) {
  const created = await ok('create_backlog_item', { projectId, request: { title, description: 'Card da validação final', origin: 'usuario', links: [] } })
  await ok('save_backlog_item', { projectId, item: { ...created, criteria } })
  return created
}
const startCard = (projectId, leader, card, script) => {
  fake.reset({ script })
  return invoke('send_request', { text: `Execute ${card.title}`, to: leader, projectId, runId: null, itemId: card.id })
}

// Cada cenário roda isolado: uma falha vira check reprovado com o erro e o roteiro segue para o próximo.
async function scenario(name, body) {
  try {
    await body()
  } catch (error) {
    check(`${name}: execução do cenário`, false, error.stack)
  }
}

// Equipe com gateway paralelo: líder → ramos (dois agentes) → junção. Sem destino a junção sai para o fim; com destino,
// ela entrega a um agente que então vai ao fim. Gravada pelo comando real save_team_flow.
async function joinTeam(name, leader, branches, destination, suffix) {
  const fork = `${GATEWAY_FORK}-${suffix}`
  const join = `${GATEWAY_JOIN}-${suffix}`
  const team = await ok('save_team', { draft: { id: null, name, instructions: null }, leaderAgent: null })
  const [first, second] = branches
  const node = (agentId, layerId, posX, posY) => ({ agentId, layerId, posX, posY })
  const gateway = (id, posX, posY) => ({ id, kind: GATEWAY_PARALLEL, posX, posY })
  const nodes = [node(leader, 'lideranca', 300, 80), node(first, 'implementacao', 150, 300), node(second, 'implementacao', 450, 300)]
  const edges = [
    flowEdge(FLOW_START, leader, { whenEvent: 'plano_aprovado', kind: 'planejar' }),
    flowEdge(leader, fork, {}),
    flowEdge(fork, first, {}),
    flowEdge(fork, second, {}),
    flowEdge(first, join, {}),
    flowEdge(second, join, {}),
  ]
  if (destination) {
    nodes.push(node(destination, 'revisao', 300, 520))
    edges.push(flowEdge(join, destination, { kind: 'revisar' }), flowEdge(destination, FLOW_END, { action: 'escalar', whenEvent: 'revisao_aprovou', kind: 'revisar' }))
  } else {
    edges.push(flowEdge(join, FLOW_END, { action: 'escalar', whenEvent: 'revisao_aprovou', kind: 'revisar' }))
  }
  const saved = await ok('save_team_flow', { teamId: team.id, draft: { nodes, gateways: [gateway(fork, 300, 200), gateway(join, 300, 420)], edges, start: null, end: null } })
  return { team, saved }
}

// Amostra decisões e chamadas concluídas do CLI até a "Validação final" abrir: devolve quantas chamadas já tinham terminado.
async function watchValidation(itemId) {
  const deadline = Date.now() + TURN_TIMEOUT_MS
  while (Date.now() < deadline) {
    const decision = (await decisionsOf(itemId))[0]
    if (decision) return { decision, callsAtOpen: fake.agentCalls().length }
    await new Promise((resolve) => setTimeout(resolve, SAMPLE_INTERVAL_MS))
  }
  return { decision: null, callsAtOpen: fake.agentCalls().length }
}

const RUN = {
  async fake() {
    const project = await selectBaseProject(evaluate)
    const projectId = project.id
    const snapshot = await ok('get_orchestration', { projectId })
    const leader = snapshot.settings.leaderAgent
    await ok('save_orchestration_settings', { projectId, settings: settings(leader) })

    const team = await ok('save_team', { draft: { id: null, name: TEAM_NAME, instructions: null }, leaderAgent: null })
    const flow = await ok('save_team_flow', {
      teamId: team.id,
      draft: {
        nodes: [{ agentId: leader, layerId: 'lideranca', posX: FLOW_NODE_X, posY: FLOW_NODE_Y }],
        gateways: [],
        edges: [flowEdge(FLOW_START, leader, { whenEvent: 'plano_aprovado', kind: 'planejar' }), flowEdge(leader, FLOW_END, { action: 'escalar', whenEvent: 'revisao_aprovou', kind: 'revisar' })],
        start: null,
        end: null,
      },
    })
    const saved = flow.teams.find((candidate) => candidate.id === team.id)
    check('semente: time criado pelo comando com o fluxo gravado (início → líder → fim) e validação manual', saved?.leaderAgent === leader && saved.finalValidation === 'manual' && flow.edges.filter((edge) => edge.teamId === team.id).length === 2, { saved, edges: flow.edges })

    await scenario('1', async () => {
      const card = await newCard(projectId, 'Validar manualmente o endpoint', [criterion('c1', CRITERION_DONE_A, true)])
      const sent = await startCard(projectId, leader, card, [LEADER_DONE])
      const decision = await waitDecision(card.id)
      const inReview = await cardOf(projectId, card.id)
      check('1: card que chega ao fim do fluxo abre a decisão "Validação final" com as opções Concluir e Devolver', sent.err === undefined && decision?.title === VALIDATION_TITLE && decision.kind === 'validacao' && JSON.stringify(decision.options) === JSON.stringify([CONCLUDE, RETURN]), { sent, decision })
      check('1: enquanto a decisão está aberta o card fica em In review', inReview?.column === IN_REVIEW, inReview?.column)
      const concluded = await invoke('answer_decision', { id: decision.id, answer: CONCLUDE })
      const done = await waitCard(projectId, card.id, (current) => current.column === DONE)
      check('1: Concluir leva o card para Done com quem concluiu = usuario', concluded.err === undefined && done?.closedBy === CLOSED_BY_USER, { concluded, column: done?.column, closedBy: done?.closedBy })
    })

    await scenario('2', async () => {
      const card = await newCard(projectId, 'Validar devolvendo o endpoint', [criterion('c1', CRITERION_DONE_A, true)])
      await startCard(projectId, leader, card, [LEADER_DONE])
      const decision = await waitDecision(card.id)
      const refused = await invoke('answer_decision', { id: decision.id, answer: RETURN })
      const afterRefusal = await cardOf(projectId, card.id)
      check('2: Devolver sem motivo é recusado com a frase "Informe o motivo da devolução." e o card continua em In review', typeof refused.err === 'string' && refused.err.includes(RETURN_MOTIVE_REQUIRED) && afterRefusal?.column === IN_REVIEW, { refused, column: afterRefusal?.column })
      fake.reset({ script: [LEADER_FIXED] })
      const returned = await invoke('answer_decision', { id: decision.id, answer: `${RETURN}: ${RETURN_MOTIVE}` })
      const calls = fake.agentCalls()
      check('2: Devolver com motivo é aceito e o líder recebe a devolução com o card e o motivo', returned.err === undefined && calls.length >= 1 && calls[0].role.startsWith('You are ') && calls[0].message.includes(`Devolvi ${card.id}`) && calls[0].message.includes(RETURN_MOTIVE), { returned, calls: calls.map((call) => call.message.slice(0, 200)) })
      const again = await invoke('answer_decision', { id: decision.id, answer: CONCLUDE })
      check('2: a decisão devolvida some (responder de novo diz que ela não existe mais)', again.err === DECISION_GONE, again)
      const reopened = await waitDecision(card.id)
      if (reopened) await invoke('answer_decision', { id: reopened.id, answer: CONCLUDE })
    })

    await scenario('3', async () => {
      await ok('set_final_validation', { teamId: team.id, mode: 'automatica' })
      const full = await newCard(projectId, 'Validar sozinho com critérios completos', [criterion('c1', CRITERION_DONE_A, true), criterion('c2', CRITERION_DONE_B, true)])
      await startCard(projectId, leader, full, [LEADER_DONE])
      const closed = await waitCard(projectId, full.id, (current) => current.column === DONE)
      const notice = `Concluí ${full.id} automaticamente: critérios 2/2.`
      check('3: automático com todos os critérios marcados conclui o card sozinho (Done, concluído pelo automático)', closed?.closedBy === CLOSED_BY_AUTOMATIC && (await decisionsOf(full.id)).length === 0, { column: closed?.column, closedBy: closed?.closedBy })
      check('3: o feed mostra o aviso da conclusão automática com os critérios', await waitUntil(async () => ((await feedHas(notice)) ? true : null), TURN_TIMEOUT_MS) === true, notice)

      const missing = await newCard(projectId, 'Validar sozinho com critério faltando', [criterion('c1', CRITERION_DONE_A, true), criterion('c2', CRITERION_MISSING, false)])
      await startCard(projectId, leader, missing, [LEADER_DONE, LEADER_FIXED])
      const back = await waitUntil(() => (fake.agentCalls().length >= 2 ? fake.agentCalls()[1] : null), TURN_TIMEOUT_MS)
      const attempt = await cardOf(projectId, missing.id)
      check('3: critério faltando devolve ao agente com o motivo e não conclui o card', back !== null && back.message.includes(`Devolvo ${missing.id}`) && back.message.includes(`critério '${CRITERION_MISSING}' não marcado`) && attempt?.column !== DONE && attempt?.autoAttempts === 1, { message: back?.message.slice(0, 240), column: attempt?.column, autoAttempts: attempt?.autoAttempts })
      const manual = await waitDecision(missing.id)
      const afterSecond = await cardOf(projectId, missing.id)
      check('3: na segunda tentativa vira decisão manual "Validação final" com o motivo, e o card fica em In review', manual?.title === VALIDATION_TITLE && JSON.stringify(manual.options) === JSON.stringify([CONCLUDE, RETURN]) && manual.detail.includes(`critério '${CRITERION_MISSING}' não marcado`) && afterSecond?.column === IN_REVIEW && fake.agentCalls().length === 2, { manual, column: afterSecond?.column, calls: fake.agentCalls().length })
      if (manual) await invoke('answer_decision', { id: manual.id, answer: CONCLUDE })
    })

    const agentList = (await ok('list_agents')).agents
    const nameOf = (id) => agentList.find((agent) => agent.id === id)?.name
    const inLayer = (layerId) => snapshot.placements.filter((placement) => placement.layerId === layerId).map((placement) => placement.agentId)
    const [branchA, branchB] = inLayer('implementacao')
    const destination = inLayer('revisao')[0]

    await scenario('4', async () => {
      await joinTeam(JOIN_TEAM_END, leader, [branchA, branchB], null, 'fim')
      const card = await newCard(projectId, 'Validar junção até o fim', [criterion('c1', CRITERION_DONE_A, true)])
      fake.reset({ script: [`Vou dividir.\n@${nameOf(branchA)}: faça a parte A`, 'Parte A pronta.', 'Parte B pronta.', 'Pronto.'], delayMs: BRANCH_DELAY_MS })
      const sent = await invoke('send_request', { text: `Execute ${card.title}`, to: leader, projectId, runId: null, itemId: card.id })
      const opened = await watchValidation(card.id)
      const calls = fake.agentCalls()
      const reviewing = await cardOf(projectId, card.id)
      const both = calls.filter((call) => call.role.startsWith(`You are ${nameOf(branchA)},`) || call.role.startsWith(`You are ${nameOf(branchB)},`)).length
      check('4: gateway paralelo com junção até o fim: a "Validação final" abre uma única vez e só quando os dois ramos chegaram (líder + 2 ramos = 3 chamadas concluídas), com o card em In review', sent.err === undefined && both === 2 && calls.length === 3 && opened.decision?.title === VALIDATION_TITLE && opened.callsAtOpen === 3 && (await decisionsOf(card.id)).length === 1 && reviewing?.column === IN_REVIEW, { sent, callsAtOpen: opened.callsAtOpen, roles: calls.map((call) => call.role.slice(0, 30)), decisions: await decisionsOf(card.id), column: reviewing?.column, activity: reviewing?.activity?.map((entry) => entry.text), feed: await feedTail() })
      if (opened.decision) await invoke('answer_decision', { id: opened.decision.id, answer: CONCLUDE })
    })

    await scenario('5', async () => {
      await joinTeam(JOIN_TEAM_TARGET, leader, [branchA, branchB], destination, 'destino')
      const card = await newCard(projectId, 'Validar junção com destino', [criterion('c1', CRITERION_DONE_A, true)])
      const branchResult = 'Entendido, sigo sem delegar.'
      fake.reset({ script: [`Vou dividir.\n@${nameOf(branchA)}: faça a parte A`, `@${nameOf(destination)}: revise já`, branchResult, branchResult, branchResult, 'Revisado na junção.'], delayMs: BRANCH_DELAY_MS })
      await invoke('send_request', { text: `Execute ${card.title}`, to: leader, projectId, runId: null, itemId: card.id })
      const asked = (name) => fake.agentCalls().filter((call) => call.role.startsWith(`You are ${name},`))
      await waitUntil(() => (asked(nameOf(destination)).length >= 1 ? true : null), TURN_TIMEOUT_MS)
      await new Promise((resolve) => setTimeout(resolve, SETTLE_MS))
      const calls = fake.agentCalls()
      const toDestination = asked(nameOf(destination))
      check('5: paralelo em que um ramo delega ao destino da junção: o destino recebe o trabalho uma única vez, na junção (com o resultado dos ramos, depois de todos eles)', toDestination.length === 1 && toDestination[0].message.includes(JOIN_RESULT_PREFIX) && toDestination[0].message.includes(`${nameOf(branchA)}:`) && toDestination[0].message.includes(`${nameOf(branchB)}:`) && calls.at(-1)?.role.startsWith(`You are ${nameOf(destination)},`) === true, { toDestination: toDestination.map((call) => call.message.slice(0, 260)), roles: calls.map((call) => call.role.slice(0, 30)) })
    })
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
