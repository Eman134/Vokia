// Falhas cobertas: mensagem do usuário só aparecer após a resposta do agente na thread,
// duplicação ao confirmar via evento ou recarregar do banco, e transição de enviando para respondendo.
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
  updatePendingActivity,
  updatePendingAgent,
} = jiti('../src/features/workHub/ephemeral/ephemeralTurnState.ts')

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

  const updated = updatePendingActivity(pending, liveActivity)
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
  const pending = updatePendingActivity(createPendingTurn('Refatora isso', target, 1_700_000_000_000), {
    tools: [{ tool: 'delegate', category: 'other', label: 'Argo', status: 'done' }],
  })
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

  const fromActivityEvent = updatePendingActivity(
    undefined,
    { tools: [], currentStepLabel: 'Rodando biome' },
    target,
    1_700_000_030_000,
  )
  assert.equal(fromActivityEvent?.phase, 'responding')
  assert.equal(fromActivityEvent?.activity?.currentStepLabel, 'Rodando biome')
  // Pending reconstruído sem texto não injeta bolha vazia do usuário na lista.
  assert.deepEqual(buildDisplayMessages('room-reload', [], fromActivityEvent), [])
})
