// E2E da OR-8 (camadas, regras e limites da orquestração). Uso (via orquestracao-rodar.sh): node e2e/orquestracao.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real com o CLI falso e banco isolado. As regras entram pelos comandos reais, o CLI falso responde pelo roteiro
// (config.script) e cada verificação lê o resultado do orquestrador: chamadas do CLI, orch_handoffs (list_movements) e decisões.
//
// Formas de falha cobertas: seta ausente (recusa), destino fora da regra (recusa com a lista de destinos), devolução no limite
// (a que passa do limite sobe decisão, não vira loop), human_gate lote/fim/nunca, enforcement off sem recusa, camada/regra
// inválidas pelos comandos, passagem registrada com camadas e tipo da regra.
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eorq'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-orquestracao'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR ?? join(OUT_DIR, 'fake')

// Agentes e nomes saem do banco no início do roteiro: líder do time, e um agente de cada camada de trabalho.
let LEADER
let IMPLEMENTER
let REVIEWER
const NAME = {}
const TURN_TIMEOUT_MS = 60000
const SETTLE_MS = 1500
const MOVEMENTS_LIMIT = 20
const FLOW_START = '__inicio'
const FLOW_END = '__fim'
const FLOW_NODE_X = 200
const FLOW_ROW_LEADER_Y = 100
const FLOW_ROW_IMPLEMENTER_Y = 210
const FLOW_ROW_REVIEWER_Y = 320
const LIMIT_TITLE = 'Limite do mapa atingido'
const BATCH_REVIEW_TITLE = 'Revisão do lote'
const TASK_REVIEW_TITLE = 'Revisão da tarefa'
const REJECTION_MARK = 'Your previous reply was rejected: '

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-orquestracao.md',
  title: 'Orquestração: camadas, regras e limites (OR-8)',
  scriptName: 'orquestracao.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/orquestracao-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke, waitForAppMount } = cdp
const fake = fakeCli(FAKE_DIR)

const TEAM = STORE('team')
const DECISIONS = STORE('decisions')

const ok = async (command, args) => {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}
const allIdle = () => evaluate(`Object.values(${TEAM}.states).every((state) => state === 'idle')`)
const pending = () => evaluate(`${DECISIONS}.pending.map((decision) => ({ id: decision.id, title: decision.title, detail: decision.detail }))`)
const movements = (projectId) => ok('list_movements', { projectId })
const request = (text, projectId) => invoke('send_request', { text, to: LEADER, projectId, runId: null, itemId: null })

const settings = (overrides = {}) => ({
  enforcement: 'on',
  leaderAgent: LEADER,
  stepMode: 'lotes',
  humanGate: 'nunca',
  maxParallel: 4,
  pairTurnLimit: 8,
  taskTurnLimit: 60,
  worktreePolicy: 'paralelo',
  ...overrides,
})
const layerDraft = (name, kind) => ({ id: null, name, description: '', kind, instructions: '' })

// Roda um roteiro: espera as chamadas esperadas do CLI e o time parar (ocioso ou com decisão nova) e devolve o que mudou.
async function runScenario(projectId, script, text, expectedCalls) {
  const movementsBefore = await movements(projectId)
  const lastMovement = movementsBefore[0]?.id ?? 0
  const decisionsBefore = new Set((await pending()).map((decision) => decision.id))
  fake.reset({ script })
  const sent = await request(text, projectId)
  if (sent.err !== undefined) throw new Error(`send_request falhou: ${JSON.stringify(sent.err)}`)
  const reached = await waitUntil(() => (fake.agentCalls().length >= expectedCalls ? true : null), TURN_TIMEOUT_MS)
  const stopped = await waitUntil(async () => {
    const decisions = await pending()
    return (await allIdle()) || decisions.some((decision) => !decisionsBefore.has(decision.id)) ? true : null
  }, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  const newMovements = (await movements(projectId)).filter((movement) => movement.id > lastMovement).reverse()
  const newDecisions = (await pending()).filter((decision) => !decisionsBefore.has(decision.id))
  return { calls: fake.agentCalls(), moves: newMovements, decisions: newDecisions, reached: reached === true, stopped: stopped === true }
}

// Decisão aberta segura o líder em "Waiting": responde com o CLI em modo livre e espera o time ficar ocioso.
async function clearDecisions() {
  fake.reset({})
  for (const decision of await pending()) await invoke('answer_decision', { id: decision.id, answer: 'ok' })
  await waitUntil(async () => ((await allIdle()) ? true : null), TURN_TIMEOUT_MS)
  await evaluate(`${DECISIONS}.pending = []`)
  await sleep(SETTLE_MS)
}

const summary = (moves) => moves.map((move) => `${move.fromAgent}>${move.toAgent}:${move.action}:${move.returnCount}`)

const RUN = {
  async fake() {
    const project = await selectBaseProject(evaluate)
    const projectId = project.id
    const snapshot = await ok('get_orchestration', { projectId })
    const agents = (await ok('list_agents')).agents
    const inLayer = (layerId) => snapshot.placements.find((placement) => placement.layerId === layerId)?.agentId
    LEADER = snapshot.settings.leaderAgent
    IMPLEMENTER = inLayer('implementacao')
    REVIEWER = inLayer('revisao')
    const nameOf = (id) => agents.find((agent) => agent.id === id)?.name
    Object.assign(NAME, { leader: nameOf(LEADER), impl: nameOf(IMPLEMENTER), rev: nameOf(REVIEWER) })
    const seeded = snapshot.layers.map((layer) => layer.id)
    check('semente: 3 camadas reais e o líder posicionado em Liderança', JSON.stringify(seeded) === JSON.stringify(['lideranca', 'implementacao', 'revisao']) && snapshot.placements.some((p) => p.agentId === LEADER && p.layerId === 'lideranca') && snapshot.edges.length === 0, { seeded, edges: snapshot.edges.length })

    // 1) criar camada e regras pelos comandos reais, com recusas do banco
    const layer = await ok('save_layer', { projectId, draft: layerDraft('Pesquisa', 'pesquisar') })
    const duplicateLayer = await invoke('save_layer', { projectId, draft: layerDraft('pesquisa', 'livre') })
    check('1: criar a camada "Pesquisa" gera o id pesquisa na última posição e nome repetido é recusado com a frase do banco', layer.id === 'pesquisa' && layer.position === 3 && duplicateLayer.err === 'Já existe uma camada com o identificador pesquisa neste projeto.', { layer, duplicateLayer })
    const teamId = snapshot.teams[0].id
    const flowNode = (agentId, layerId, posY) => ({ agentId, layerId, posX: FLOW_NODE_X, posY })
    const flowEdge = (fromNode, toNode, action, extra = {}) => ({ fromNode, toNode, link: 'fluxo', syncMode: 'sincrona', whenEvent: 'tarefa_concluida', isDefault: false, action, kind: 'implementar', turnLimit: null, curve: 0, ...extra })
    const flowDraft = (edges) => ({
      nodes: [flowNode(LEADER, 'lideranca', FLOW_ROW_LEADER_Y), flowNode(IMPLEMENTER, 'implementacao', FLOW_ROW_IMPLEMENTER_Y), flowNode(REVIEWER, 'revisao', FLOW_ROW_REVIEWER_Y)],
      gateways: [],
      edges,
      start: null,
      end: null,
    })
    const flowEdges = [
      flowEdge(FLOW_START, LEADER, 'delegar', { whenEvent: 'plano_aprovado', kind: 'planejar' }),
      flowEdge(LEADER, IMPLEMENTER, 'delegar'),
      flowEdge(IMPLEMENTER, REVIEWER, 'delegar', { kind: 'revisar' }),
      flowEdge(REVIEWER, IMPLEMENTER, 'devolver', { whenEvent: 'revisao_reprovou', turnLimit: 1 }),
      flowEdge(REVIEWER, FLOW_END, 'escalar', { whenEvent: 'revisao_aprovou', kind: 'revisar' }),
    ]
    const saved = await ok('save_team_flow', { teamId, draft: flowDraft(flowEdges) })
    const duplicateEdge = await invoke('save_team_flow', { teamId, draft: flowDraft([...flowEdges, flowEdge(LEADER, IMPLEMENTER, 'delegar')]) })
    const afterFlow = await ok('get_orchestration', { projectId })
    const lineEdges = afterFlow.edges.filter((edge) => edge.fromNode !== FLOW_START)
    check('1: 4 setas gravadas e relidas do banco (delegar, delegar, devolver, escalar), mais a de início no líder', saved.edges.length === 5 && lineEdges.length === 4 && lineEdges.map((edge) => edge.action).join() === 'delegar,delegar,devolver,escalar' && afterFlow.edges.some((edge) => edge.fromNode === FLOW_START && edge.toNode === LEADER), afterFlow.edges)
    check('1: seta duplicada é recusada com a frase do banco e o fluxo gravado não muda', duplicateEdge.err === `O campo edges da orquestração não aceita o valor "${LEADER}".` && (await ok('get_orchestration', { projectId })).edges.length === 5, duplicateEdge)

    // 2) delegação entre camadas permitidas, com a passagem registrada
    await ok('save_orchestration_settings', { projectId, settings: settings() })
    const allowed = await runScenario(projectId, [`Passo a ${NAME.impl}.\n@${NAME.impl}: implemente o endpoint`, 'Endpoint pronto.'], `${NAME.leader}, peça a ${NAME.impl} o endpoint`, 2)
    check('2: delegação Liderança → Implementação é entregue (2ª chamada do CLI é o agente da camada)', allowed.reached && allowed.calls[1]?.role.startsWith(`You are ${NAME.impl},`) && allowed.calls[1].message.includes('implemente o endpoint'), allowed.calls.map((call) => call.role.slice(0, 20)))
    const first = allowed.moves[0]
    check('2: orch_handoffs registra líder→implementador com camadas, ação e tipo da regra', allowed.moves.length === 1 && first.fromAgent === LEADER && first.toAgent === IMPLEMENTER && first.fromLayer === 'lideranca' && first.toLayer === 'implementacao' && first.action === 'delegar' && first.kind === 'implementar' && first.returnCount === 0, allowed.moves)
    check('2: sem recusa no caminho feliz (nenhuma mensagem do CLI traz a rejeição)', allowed.calls.every((call) => !call.message.includes(REJECTION_MARK)), allowed.calls.length)

    // 3) delegação sem regra é recusada e nada é registrado
    const refused = await runScenario(projectId, [`@${NAME.rev}: revise já`, `Entendido, não delego a ${NAME.rev}.`], `${NAME.leader}, peça a ${NAME.rev} a revisão`, 2)
    const retry = refused.calls[1]?.message ?? ''
    check('3: sem seta Liderança → Revisão, o líder recebe a rejeição com a camada e os destinos permitidos', refused.reached && retry.includes(REJECTION_MARK) && retry.includes(`não é um destino permitido para ${NAME.leader}`) && retry.includes('Destinos permitidos:') && retry.includes(NAME.impl), retry.slice(0, 300))
    check('3: o agente da camada Revisão nunca é chamado e nenhuma passagem é registrada', refused.calls.every((call) => !call.role.startsWith(`You are ${NAME.rev},`)) && refused.moves.length === 0, { roles: refused.calls.map((call) => call.role.slice(0, 16)), moves: refused.moves })

    // 4) devolução até o limite (1): a segunda devolução sobe decisão em vez de virar loop
    const chain = [`@${NAME.impl}: implemente o endpoint`, `@${NAME.rev}: revise o endpoint`, `@${NAME.impl}: corrija o nome da rota`, `@${NAME.rev}: revise a correção`, `@${NAME.impl}: corrija o retorno`]
    const limited = await runScenario(projectId, chain, `${NAME.leader}, peça a ${NAME.impl} o endpoint e a revisão`, 5)
    check('4: a 1ª devolução Revisão → Implementação passa com contagem 1 e a 2ª não é registrada', JSON.stringify(summary(limited.moves)) === JSON.stringify([`${LEADER}>${IMPLEMENTER}:delegar:0`, `${IMPLEMENTER}>${REVIEWER}:delegar:0`, `${REVIEWER}>${IMPLEMENTER}:devolver:1`, `${IMPLEMENTER}>${REVIEWER}:delegar:0`]), summary(limited.moves))
    const limitDecision = limited.decisions.find((decision) => decision.title === LIMIT_TITLE)
    check('4: o estouro sobe a decisão "Limite do mapa atingido" dizendo quem devolveu a quem e o limite', limitDecision !== undefined && limitDecision.detail.includes(`${NAME.rev} passou trabalho a ${NAME.impl} 1 vezes nesta task (limite da linha: 1)`), limited.decisions)
    check('4: o orquestrador parou no estouro (5 chamadas do CLI, nenhuma a mais)', limited.calls.length === 5, limited.calls.length)
    await clearDecisions()

    // 5) human_gate: lote, fim e nunca no fim da cadeia revisada
    const approval = [`@${NAME.impl}: implemente o endpoint`, `@${NAME.rev}: revise o endpoint`, 'Aprovado, sem ressalvas.']
    for (const [gate, title] of [['lote', BATCH_REVIEW_TITLE], ['fim', TASK_REVIEW_TITLE]]) {
      await ok('save_orchestration_settings', { projectId, settings: settings({ humanGate: gate }) })
      const gated = await runScenario(projectId, approval, `${NAME.leader}, peça a ${NAME.impl} o endpoint e a revisão`, 3)
      const review = gated.decisions.find((decision) => decision.title === title)
      check(`5: human_gate ${gate} → decisão "${title}" ao fim da cadeia, citando a camada que chama o usuário`, review !== undefined && review.detail.includes('chama você') && gated.decisions.length === 1, gated.decisions)
      await clearDecisions()
    }
    await ok('save_orchestration_settings', { projectId, settings: settings({ humanGate: 'nunca' }) })
    const never = await runScenario(projectId, approval, `${NAME.leader}, peça a ${NAME.impl} o endpoint e a revisão`, 3)
    check('5: human_gate nunca → nenhuma decisão de revisão e o time termina ocioso', never.reached && never.decisions.length === 0 && (await allIdle()), never.decisions)

    // 6) enforcement off: entrega o que hoje seria recusado, sem rejeição, e só registra a passagem
    await ok('save_orchestration_settings', { projectId, settings: settings({ enforcement: 'off' }) })
    const open = await runScenario(projectId, [`@${NAME.rev}: revise já`, 'Revisado.'], `${NAME.leader}, peça a ${NAME.rev} a revisão`, 2)
    check('6: com enforcement off, a delegação sem seta Liderança → Revisão chega ao agente da camada Revisão e nenhuma rejeição aparece', open.reached && open.calls[1]?.role.startsWith(`You are ${NAME.rev},`) && open.calls.every((call) => !call.message.includes(REJECTION_MARK)), open.calls.map((call) => call.role.slice(0, 16)))
    const loose = open.moves[0]
    check('6: a passagem líder→revisor é registrada com as camadas reais, ação padrão delegar e contagem 0', open.moves.length === 1 && loose.fromAgent === LEADER && loose.toAgent === REVIEWER && loose.fromLayer === 'lideranca' && loose.toLayer === 'revisao' && loose.action === 'delegar' && loose.returnCount === 0, open.moves)
    check('6: enforcement off não sobe decisão de limite nem de revisão', open.decisions.length === 0, open.decisions)

    const history = await movements(projectId)
    check(`orch_handoffs: ${history.length} passagens persistidas, todas com projeto e agentes preenchidos`, history.length > 0 && history.length <= MOVEMENTS_LIMIT && history.every((move) => move.fromAgent && move.toAgent && move.action), history.length)
    check('seta de devolução (limite 1) continua a gravada no banco ao fim', (await ok('get_orchestration', { projectId })).edges.find((edge) => edge.action === 'devolver')?.turnLimit === 1)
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
