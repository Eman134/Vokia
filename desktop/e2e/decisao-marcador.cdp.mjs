// E2E dos itens 104 (marcador #decisao vira decisão real) e 105 (resposta de decisão edita o card de origem).
// Uso (via decisao-marcador-rodar.sh): node e2e/decisao-marcador.cdp.mjs <pre|run|report> <104|105>
// App Tauri real, CLI falso em e2e/fake-claude com --mcp-config: o agente tem ferramentas e mesmo assim escreve o marcador.
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-decisao-marcador'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-decisao-marcador'
const POLL_MS = 200
const WAIT_MS = 30000
const IDLE_WAIT_MS = 60000
const VOKIA_EVENT = 'vokia://event'
const AGENT = 'axiom'
const MARKER = '#decisao'
const MCP_CONFIG_FLAG = '--mcp-config'
const REJECTION_PREFIX = 'Your previous reply was rejected: '
const CHOICE_WITHOUT_OPTIONS = 'Uma decisão do tipo escolha precisa de opções.'
const CHOICE_TITLE = 'Qual caminho seguir?'
const MALFORMED_TITLE = 'Escolha sem opções'
const ORIGIN_TITLE = 'Menu de edição nas threads'
const DUPLICATE_TITLE = '  menu de EDICAO   nas threads. '
const TRIAGE_QUESTION = 'Remover pede confirmação?'
const ANSWERED_DESCRIPTION = 'Editar e remover pelo menu; remover pede confirmação.'
const CONTINUE_CARD_HINT = 'update_card'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-decisao-marcador.md',
  title: 'Itens 104 e 105 · Decisão por marcador e resposta no card de origem',
  scriptName: 'decisao-marcador.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/decisao-marcador-rodar.sh',
})
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke } = cdp
const fake = fakeCli(FAKE_DIR ?? '')

function verify(name, passed, observed) {
  const text = JSON.stringify(observed)
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
}

async function waitUntilTrue(read, description, timeoutMs = WAIT_MS) {
  const deadline = Date.now() + timeoutMs
  let last
  while (Date.now() < deadline) {
    last = await read()
    if (last) return last
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | último=${JSON.stringify(last)}`)
}

const events = () => evaluate('window.__events ?? []')
const eventsOf = async (type, itemId) => (await events()).filter((event) => event.type === type && event.itemId === itemId)
const idle = () => waitUntilTrue(() => evaluate(`!['sending', 'thinking'].includes(${STORE('team')}.states.${AGENT})`), 'agente sem pedido em curso', IDLE_WAIT_MS)
const createCard = async (projectId, title) => {
  const created = await invoke('create_backlog_item', { projectId, request: { title, description: null, origin: 'usuario', links: [] } })
  if (created.err !== undefined) throw new Error(`create_backlog_item falhou: ${JSON.stringify(created.err)}`)
  return created.ok
}
const cardById = async (projectId, id) => {
  const listed = await invoke('list_backlog', { projectId })
  if (listed.err !== undefined) throw new Error(`list_backlog falhou: ${JSON.stringify(listed.err)}`)
  return listed.ok.items.find((item) => item.id === id)
}
const agentText = async (itemId) => (await eventsOf('message', itemId)).filter((event) => event.from === AGENT).map((event) => event.text)

async function phase104() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate)
  await evaluate(`(() => { window.__events = []; const handler = window.__TAURI_INTERNALS__.transformCallback((e) => window.__events.push(e.payload)); return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: '${VOKIA_EVENT}', target: { kind: 'Any' }, handler }) })()`)

  // crit 1 e 2: agente com MCP responde com o marcador em vez de chamar request_decision.
  const choiceCard = await createCard(project.id, 'Card da decisão por marcador')
  fake.reset({ script: [`Preciso que você escolha.\n${MARKER} escolha|${CHOICE_TITLE}|Contexto da escolha|Caminho A;Caminho B`, 'Seguindo pelo caminho A.'] })
  const sent = await invoke('send_request', { to: AGENT, projectId: project.id, text: 'implemente o menu das threads', itemId: choiceCard.id })
  const failures = (await events()).filter((event) => event.type === 'error' || event.isError)
  verify('preparo: send_request aceito e o fluxo não falhou', sent.err === undefined && sent.ok !== 'failed', { sent, failures })
  const decision = await waitUntilTrue(async () => (await events()).find((event) => event.type === 'decision' && event.title === CHOICE_TITLE) ?? false, `evento decision "${CHOICE_TITLE}"`)
  const firstCall = fake.agentCalls()[0]
  verify('preparo: o agente rodou com ferramentas MCP (--mcp-config no argv do CLI)', firstCall?.argv?.includes(MCP_CONFIG_FLAG), firstCall?.argv)
  verify('crit 1: o marcador vira decisão do painel com as opções A e B, ligada ao card e ao agente', decision.agent === AGENT && decision.itemId === choiceCard.id && JSON.stringify(decision.options) === JSON.stringify(['Caminho A', 'Caminho B']) && decision.detail === 'Contexto da escolha', { decision, sent })
  await idle()
  const resultsBeforeAnswer = await eventsOf('task-result', choiceCard.id)
  verify('crit 1: o turno que termina com decisão aberta não gera cartão "Tarefa concluída"', resultsBeforeAnswer.length === 0, resultsBeforeAnswer)
  const shown = await agentText(choiceCard.id)
  verify('crit 2: a fala do agente aparece sem a linha #decisao', shown.some((text) => text.includes('Preciso que você escolha.')) && shown.every((text) => !text.includes(MARKER)), shown)
  const answered = await invoke('answer_decision', { id: decision.id, answer: 'Caminho A' })
  await waitUntilTrue(async () => fake.agentCalls().length >= 2, 'turno de continuação depois da resposta')
  verify('crit 1: a resposta à decisão volta ao agente', answered.err === undefined && fake.agentCalls()[1].message.includes('Caminho A'), { answered, message: fake.agentCalls()[1]?.message?.slice(0, 200) })
  await idle()

  // crit 3: marcador sem opções numa escolha é recusado e vira aviso na atividade do card.
  const malformedCard = await createCard(project.id, 'Card do marcador malformado')
  fake.reset({ script: [`Vou perguntar.\n${MARKER} escolha|${MALFORMED_TITLE}|Sem opções|`, 'Entendido, sigo sem decisão.'] })
  await invoke('send_request', { to: AGENT, projectId: project.id, text: 'revise o login', itemId: malformedCard.id })
  await waitUntilTrue(async () => fake.agentCalls().length >= 2, 'nova chamada do agente depois da recusa')
  await idle()
  const retry = fake.agentCalls()[1]?.message ?? ''
  verify('crit 3: o agente recebe a recusa com o motivo do formato', retry.includes(REJECTION_PREFIX) && retry.includes(CHOICE_WITHOUT_OPTIONS), retry.slice(0, 300))
  const activity = (await cardById(project.id, malformedCard.id))?.activity?.map((entry) => entry.text) ?? []
  verify('crit 3: a atividade do card registra o erro de formato do marcador', activity.some((text) => text.includes(CHOICE_WITHOUT_OPTIONS)), activity)
  const malformedDecisions = (await events()).filter((event) => event.type === 'decision' && event.title === MALFORMED_TITLE)
  verify('crit 3: o marcador malformado não abre decisão', malformedDecisions.length === 0, malformedDecisions)
  const malformedShown = await agentText(malformedCard.id)
  verify('crit 3: o marcador malformado não aparece cru na conversa', malformedShown.every((text) => !text.includes(MARKER)), malformedShown)

  // regressão: resposta comum com ferramentas segue terminando sem decisão.
  const plainCard = await createCard(project.id, 'Card sem decisão')
  fake.reset({ script: ['Feito, sem perguntas.'] })
  const plain = await invoke('send_request', { to: AGENT, projectId: project.id, text: 'oi', itemId: plainCard.id })
  await idle()
  const plainDecisions = (await events()).filter((event) => event.type === 'decision' && event.itemId === plainCard.id)
  verify('regressão: resposta comum termina "finished" sem decisão', plain.ok === 'finished' && plainDecisions.length === 0, { plain, plainDecisions })
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function phase105() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate)
  await evaluate(`(() => { window.__events = []; const handler = window.__TAURI_INTERNALS__.transformCallback((e) => window.__events.push(e.payload)); return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: '${VOKIA_EVENT}', target: { kind: 'Any' }, handler }) })()`)
  const origin = await createCard(project.id, ORIGIN_TITLE)
  const cardsBefore = (await invoke('list_backlog', { projectId: project.id })).ok.items.length
  const continuation = `ferramentas ${JSON.stringify([
    ['create_card', { title: DUPLICATE_TITLE, description: 'card novo para a resposta' }],
    ['update_card', { id: origin.id, description: ANSWERED_DESCRIPTION }],
  ])}`
  fake.reset({ script: [`Antes de planejar:
${MARKER} pergunta|${TRIAGE_QUESTION}|Triagem do menu|`, continuation] })
  await invoke('send_request', { to: AGENT, projectId: project.id, text: 'faça a triagem do menu das threads', itemId: origin.id })
  const decision = await waitUntilTrue(async () => (await events()).find((event) => event.type === 'decision' && event.title === TRIAGE_QUESTION) ?? false, `evento decision "${TRIAGE_QUESTION}"`)
  await idle()
  await invoke('answer_decision', { id: decision.id, answer: 'sim, com confirmação antes de remover' })
  await waitUntilTrue(async () => fake.agentCalls().length >= 2, 'turno da resposta à decisão')
  await idle()
  const answerCall = fake.agentCalls()[1]
  verify('crit 1: a resposta volta ao agente com o card de origem e a instrução de atualizá-lo', answerCall.message.includes(origin.id) && answerCall.message.includes(CONTINUE_CARD_HINT), answerCall.message.slice(0, 600))
  const refusal = answerCall.reply.split(' | ')[0]
  verify('crit 2: create_card com título equivalente (caixa, acento, espaços e ponto) é recusado com o id do card de origem', refusal.startsWith('Erro de create_card') && refusal.includes(origin.id) && refusal.includes(CONTINUE_CARD_HINT), refusal)
  const items = (await invoke('list_backlog', { projectId: project.id })).ok.items
  verify('crit 1: nenhum card novo foi criado', items.length === cardsBefore, items.map((item) => `${item.id}:${item.title}`))
  const updated = items.find((item) => item.id === origin.id)
  verify('crit 1: o card de origem recebeu a descrição da resposta', updated?.description === ANSWERED_DESCRIPTION, updated?.description)
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await (PHASE === '105' ? phase105() : phase104())
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
