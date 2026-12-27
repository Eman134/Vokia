// Falhas cobertas: mensagem do usuário só aparecer após a resposta do agente na thread,
// duplicação ao confirmar via evento ou recarregar do banco, e transição de enviando para respondendo.
// Mensagem no meio do turno: pedido original indo para o fim da conversa, relógio do trecho antigo, aviso de comando
// parado contando desde o início do turno e aviso de leitura que não some.
// Execução: cd desktop && node --test tests/ephemeral-turn-state-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const {
  buildDisplayMessages,
  completeTurnMessages,
  confirmPendingUserMessage,
  createPendingTurn,
  createQueuedMessage,
  hydratePendingTurn,
  parseEphemeralActivity,
  parseEphemeralUsage,
  applySpeakerActivity,
  finishBranch,
  speakingTurns,
  startBranch,
  updatePendingAgent,
  waitsToReadMessage,
} = jiti('../src/features/workHub/ephemeral/ephemeralTurnState.ts')

const ember = { agentId: 'ember', agentName: 'Ember' }
const target = {
  targetAgentId: 'ember',
  targetAgentName: 'Ember',
  providerId: 'claude',
  model: 'sonnet',
}

test('exibe imediatamente a mensagem do usuário como enviando mesmo em thread nova', () => {
  const pending = createPendingTurn('Oi, tudo bem?', target, 1_700_000_000_000)
  assert.equal(pending.phase, 'sending')

  const displayed = buildDisplayMessages('room-1', [], pending)
  assert.equal(displayed.length, 1)
  assert.equal(displayed[0].fromAgent, 'user')
  assert.equal(displayed[0].text, 'Oi, tudo bem?')
  assert.equal(displayed[0].pending, true)
})

test('confirmação via evento substitui mensagem otimista sem duplicar e muda fase para responding', () => {
  const pending = createPendingTurn('Analisa esse arquivo', target, 1_700_000_000_000)
  const persistedUser = {
    id: 42,
    roomId: 'room-1',
    fromAgent: 'user',
    toAgent: 'Ember',
    text: 'Analisa esse arquivo',
    activity: null,
    usage: null,
    createdAt: 1_700_000_001,
  }

  const confirmed = confirmPendingUserMessage([], pending, persistedUser)
  assert.equal(confirmed.pending?.phase, 'responding')
  assert.equal(confirmed.pending?.persistedUserMessageId, 42)
  assert.equal(confirmed.messages.length, 1)

  const displayed = buildDisplayMessages('room-1', confirmed.messages, confirmed.pending)
  assert.equal(displayed.length, 1)
  assert.equal(displayed[0].id, 42)
  assert.equal(displayed[0].pending, undefined)
})

test('recarregar do banco durante o turno não duplica a mensagem do usuário', () => {
  const pending = createPendingTurn('Primeira pergunta', target, 1_700_000_000_000)
  const reloadedFromDb = [
    {
      id: 10,
      roomId: 'room-1',
      fromAgent: 'user',
      toAgent: 'Ember',
      text: 'Primeira pergunta',
      activity: null,
      usage: null,
      createdAt: 1_700_000_002,
    },
  ]

  const displayed = buildDisplayMessages('room-1', reloadedFromDb, pending)
  assert.equal(displayed.length, 1)
  assert.equal(displayed[0].id, 10)
})

test('conclusão do turno adiciona resposta do agente sem duplicar mensagem do usuário já confirmada', () => {
  const userMessage = {
    id: 50,
    roomId: 'room-1',
    fromAgent: 'user',
    toAgent: 'Ember',
    text: 'Resumo?',
    activity: null,
    usage: null,
    createdAt: 1_700_000_001,
  }
  const assistantMessage = {
    id: 51,
    roomId: 'room-1',
    fromAgent: 'Ember',
    toAgent: 'user',
    text: 'Aqui está o resumo.',
    activity: null,
    usage: null,
    createdAt: 1_700_000_005,
  }

  const finalMessages = completeTurnMessages([userMessage], {
    userMessage,
    assistantMessage,
    error: null,
  })
  assert.deepEqual(
    finalMessages.map((m) => m.id),
    [50, 51],
  )
})

test('atualiza atividade em tempo real e converte atividade persistida da mensagem', () => {
  const pending = createPendingTurn('Lista os comandos', target, 1_700_000_000_000)
  const liveActivity = {
    tools: [{ tool: 'shell', category: 'command', label: 'vokia-cli commands', status: 'running' }],
    currentStepLabel: 'Executando vokia-cli commands',
  }

  const updated = applySpeakerActivity(pending, ember, liveActivity, target)
  assert.equal(updated?.phase, 'responding')
  assert.equal(updated?.activity?.tools.length, 1)
  assert.equal(updated?.activity?.currentStepLabel, 'Executando vokia-cli commands')

  const parsed = parseEphemeralActivity(JSON.stringify(liveActivity))
  assert.equal(parsed?.tools.length, 1)
  assert.equal(parsed?.tools[0].tool, 'shell')
  assert.equal(parseEphemeralActivity(null), null)
  assert.equal(parseEphemeralActivity('{invalido'), null)
})

test('troca de agente em delegação limpa atividade anterior, enfileira mensagens e converte uso', () => {
  const pending = applySpeakerActivity(
    createPendingTurn('Refatora isso', target, 1_700_000_000_000),
    ember,
    { tools: [{ tool: 'delegate', category: 'other', label: 'Argo', status: 'done' }] },
    target,
  )
  const delegated = updatePendingAgent(pending, {
    targetAgentId: 'argo',
    targetAgentName: 'Argo',
    providerId: 'claude',
    model: 'opus',
  })
  assert.equal(delegated?.targetAgentId, 'argo')
  assert.equal(delegated?.activity, undefined)

  const queued = createQueuedMessage('Próximo passo', target)
  assert.equal(queued.text, 'Próximo passo')

  const usage = parseEphemeralUsage(JSON.stringify({ model: 'claude-sonnet-4-6', inputTokens: 120, outputTokens: 45 }))
  assert.equal(usage?.model, 'claude-sonnet-4-6')
  assert.equal(parseEphemeralUsage(null), null)
})

test('reidrata turno ativo após reload e reconstrói pending quando eventos ao vivo chegam sem estado local', () => {
  const hydrated = hydratePendingTurn(
    {
      roomId: 'room-reload',
      text: 'Abrir PR',
      cwdOverride: null,
      executionMode: null,
      agentId: 'claude',
      agentName: 'Claude',
      providerId: 'claude',
      model: 'sonnet',
      startedAt: 1_700_000_010_000,
    },
    target,
  )
  assert.equal(hydrated.phase, 'responding')
  assert.equal(hydrated.targetAgentId, 'claude')
  assert.equal(hydrated.startedAt, 1_700_000_010_000)

  const fromAgentEvent = updatePendingAgent(undefined, target, 1_700_000_020_000)
  assert.equal(fromAgentEvent.phase, 'responding')
  assert.equal(fromAgentEvent.targetAgentId, 'ember')

  const fromActivityEvent = applySpeakerActivity(
    undefined,
    ember,
    { tools: [], currentStepLabel: 'Rodando biome' },
    target,
    1_700_000_030_000,
  )
  assert.equal(fromActivityEvent?.phase, 'responding')
  assert.equal(fromActivityEvent?.activity?.currentStepLabel, 'Rodando biome')
  // Pending reconstruído sem texto não injeta bolha vazia do usuário na lista.
  assert.deepEqual(buildDisplayMessages('room-reload', [], fromActivityEvent), [])
})

const message = (id, fromAgent, toAgent, text) => ({ id, roomId: 'r', fromAgent, toAgent, text, activity: null, usage: null, createdAt: id })
const shell = (callId, status) => ({ callId, name: 'Bash', category: 'command', target: 'npm test', status })

test('mensagem no meio do turno começa outro trecho e mantém a ordem da conversa', () => {
  const [asked, recap, question, answer] = [
    message(1, 'user', 'Ember', 'Corrija'),
    message(2, 'ember', 'user', 'Editei o arquivo'),
    message(3, 'user', 'Ember', 'Travou?'),
    message(4, 'ember', 'user', 'Pronto'),
  ]
  const first = confirmPendingUserMessage([], createPendingTurn('Corrija', target, 1000), asked, 1100)
  assert.equal(first.pending.startedAt, 1000, 'a mensagem que abre o turno não reinicia o relógio')
  const working = applySpeakerActivity(first.pending, ember, { tools: [shell('a', 'running')] }, target, 5000)
  assert.equal(working.activityAt, 5000)

  const steered = confirmPendingUserMessage([asked, recap], working, question, 9000)
  assert.equal(steered.pending.startedAt, 9000)
  assert.equal(steered.pending.activityAt, 9000)
  assert.equal(waitsToReadMessage(steered.pending), true)
  assert.equal(waitsToReadMessage(applySpeakerActivity(steered.pending, ember, { tools: [shell('a', 'ok')] }, target)), false)
  assert.equal(waitsToReadMessage(applySpeakerActivity(steered.pending, ember, { tools: [shell('a', 'running')], userReply: 'Não' }, target)), false)

  const done = completeTurnMessages(steered.messages, { userMessage: asked, assistantMessage: answer, error: null })
  assert.deepEqual(done.map((entry) => entry.id), [1, 2, 3, 4])
})

test('enviar agora mantém a ordem quando o turno falha e quando a tela recarrega', () => {
  const asked = message(1, 'user', 'Ember', 'Crie um projeto')
  const correction = message(2, 'user', 'Ember', 'No vokia*')

  const failed = completeTurnMessages([asked, correction], { userMessage: asked, assistantMessage: null, error: 'falhou' })
  assert.deepEqual(failed.map((entry) => entry.id), [1, 2])

  const running = { roomId: 'r', text: asked.text, cwdOverride: null, executionMode: null, agentId: 'ember', agentName: 'Ember', providerId: null, model: null, startedAt: 1000 }
  const reopened = buildDisplayMessages('r', [asked, correction], hydratePendingTurn(running, target))
  assert.deepEqual(reopened.map((entry) => entry.id), [1, 2])
})

test('com agentes em paralelo só o que recebeu a mensagem começa outro trecho', () => {
  const lumen = { ...target, targetAgentId: 'lumen', targetAgentName: 'Lumen' }
  const argo = { ...target, targetAgentId: 'argo', targetAgentName: 'Argo' }
  const pending = startBranch(startBranch(undefined, lumen, target, 1000), argo, target, 1000)
  const [first, second] = speakingTurns(confirmPendingUserMessage([], pending, message(9, 'user', 'Lumen', 'Travou?'), 7000).pending)
  assert.deepEqual([first.startedAt, second.startedAt], [7000, 1000])
})

test('agentes em paralelo aparecem cada um com a própria atividade e quem delegou volta quando terminam', () => {
  const activity = (label) => ({ tools: [], currentStepLabel: label })
  const argo = { ...target, targetAgentId: 'argo', targetAgentName: 'Argo' }
  const speakers = (turn) => speakingTurns(turn).map((entry) => [entry.targetAgentId, entry.activity?.currentStepLabel])

  let turn = applySpeakerActivity(createPendingTurn('Compare', target), ember, activity('Delegando'), target)
  assert.deepEqual(speakers(turn), [['ember', 'Delegando']])

  turn = startBranch(turn, argo, target)
  // O início do Lumen se perdeu (janela recarregada): a atividade dele não pode virar a do Ember.
  turn = applySpeakerActivity(turn, { agentId: 'lumen', agentName: 'Lumen' }, activity('Lendo CSS'), target)
  turn = applySpeakerActivity(turn, { agentId: 'argo', agentName: 'Argo' }, activity('Lendo Rust'), target)
  assert.equal(turn.targetAgentId, 'ember')
  assert.deepEqual(speakers(turn), [['argo', 'Lendo Rust'], ['lumen', 'Lendo CSS']])

  turn = finishBranch(turn, 'argo')
  assert.deepEqual(speakers(turn), [['lumen', 'Lendo CSS']])
  turn = finishBranch(turn, 'lumen')
  assert.deepEqual(speakers(turn), [['ember', undefined]])
})
