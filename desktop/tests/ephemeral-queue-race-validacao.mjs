// Falhas cobertas nos stores reais (useEphemeral e useRequests):
// 1. onTurnFinished chegando ANTES da promise de send_ephemeral_turn resolver (não pode apagar pending de M1 nem puxar M2);
// 2. promise de send_ephemeral_turn resolvendo ANTES do evento ephemeral:turn-finished (turnId impede double-drain de M2);
// 3. sendQueuedNow com steering entregue enquanto o turno termina (sem duplo envio nem item fantasma);
// 4. useRequests: remoção da fila/SQLite ocorre no início de send_request (aberto), edit/remove bloqueados em voo, e ahead sem dupla contagem.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const listeners = new Map()
const callbacks = new Map()
let nextCallbackId = 1
const calls = []
const deferredTurns = []
let steerDeferred = null
let sendRequestDeferred = null
let nextQueueDbId = 1
let nextMsgId = 1
const busy = new Set()

const deferred = () => {
  let resolve
  let reject
  const promise = new Promise((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

const makeTurnResult = (roomId, text, turnId) => ({
  turnId,
  userMessage: {
    id: nextMsgId++,
    roomId,
    fromAgent: 'user',
    toAgent: 'Ember',
    text,
    activity: null,
    usage: null,
    createdAt: Date.now(),
  },
  assistantMessage: {
    id: nextMsgId++,
    roomId,
    fromAgent: 'ember',
    toAgent: 'user',
    text: `ok:${text}`,
    activity: null,
    usage: null,
    createdAt: Date.now(),
  },
  error: null,
})

function emitEvent(eventName, payload) {
  for (const cbId of listeners.get(eventName) ?? []) {
    callbacks.get(cbId)?.({ payload })
  }
}

globalThis.window = globalThis
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (command, args) => {
    calls.push({ command, args })
    if (command === 'plugin:event|listen') {
      const list = listeners.get(args.event) ?? []
      list.push(args.handler)
      listeners.set(args.event, list)
      return args.handler
    }
    if (command === 'plugin:event|unlisten') return null
    if (command === 'send_ephemeral_turn') {
      const slot = { args, ...deferred() }
      deferredTurns.push(slot)
      return slot.promise
    }
    if (command === 'steer_ephemeral_turn') {
      steerDeferred = { args, ...deferred() }
      return steerDeferred.promise
    }
    if (
      command === 'list_active_ephemeral_turns' ||
      command === 'list_interrupted_ephemeral_turns' ||
      command === 'list_ephemeral_room_errors' ||
      command === 'list_ephemeral_rooms' ||
      command === 'list_global_active_threads' ||
      command === 'list_pinned_threads' ||
      command === 'list_recent_channels'
    ) return []
    if (command === 'list_queued_requests' || command === 'list_agent_pauses') return []
    if (command === 'request_target') return { agent: args.args.to, busy: busy.has(args.args.to) }
    if (command === 'enqueue_queued_request') return { id: nextQueueDbId++ }
    if (command === 'send_request') {
      if (sendRequestDeferred) return sendRequestDeferred.promise
      return 'queued'
    }
    if (command === 'check_connection') return true
    return null
  },
  transformCallback: (fn) => {
    const id = nextCallbackId++
    callbacks.set(id, fn)
    return id
  },
  unregisterCallback: (id) => {
    callbacks.delete(id)
  },
}
globalThis.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
setActivePinia(createPinia())
const { useEphemeral } = jiti('../src/features/workHub/ephemeral/useEphemeral.ts')
const { submitRoomTurn } = jiti('../src/features/workHub/ephemeral/submitRoomTurn.ts')
const { useWorkHub } = jiti('../src/features/workHub/useWorkHub.ts')
const { useRequests } = jiti('../src/features/team/useRequests.ts')
const { useFeed } = jiti('../src/features/team/useFeed.ts')
const { useConnection } = jiti('../src/features/team/useConnection.ts')

const settle = () => new Promise((resolve) => setTimeout(resolve, 15))
const TARGET = { targetAgentId: 'ember', targetAgentName: 'Ember', providerId: 'claude', model: 'sonnet' }

test('ordem 1: onTurnFinished antes da promise de T0 não apaga pending de M1 nem puxa M2', async () => {
  const ephemeral = useEphemeral()
  const roomId = 'room-order-1'
  deferredTurns.length = 0
  await settle()

  const t0Promise = ephemeral.sendTurn(roomId, 'T0', undefined, TARGET)
  ephemeral.enqueueMessage(roomId, 'M1', TARGET)
  ephemeral.enqueueMessage(roomId, 'M2', TARGET)
  ephemeral.enqueueMessage(roomId, 'M3', TARGET)

  // Backend emite finished de T0 ANTES da promise resolver.
  emitEvent('ephemeral:turn-finished', { roomId, turnId: 'turn-t0', error: null, interrupted: null })
  await settle()

  assert.equal(deferredTurns.length, 2)
  assert.equal(deferredTurns[1].args.text, 'M1')
  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M1')
  assert.deepEqual(ephemeral.queuedOf(roomId).map((m) => m.text), ['M2', 'M3'])

  // Promise atrasada de T0 resolve: NÃO pode apagar pending de M1 nem puxar M2.
  deferredTurns[0].resolve(makeTurnResult(roomId, 'T0', 'turn-t0'))
  await t0Promise
  await settle()

  assert.equal(deferredTurns.length, 2)
  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M1')
  assert.deepEqual(ephemeral.queuedOf(roomId).map((m) => m.text), ['M2', 'M3'])

  // Encerra M1 normalmente -> puxa M2 e mantém M3.
  emitEvent('ephemeral:turn-finished', { roomId, turnId: 'turn-m1', error: null, interrupted: null })
  deferredTurns[1].resolve(makeTurnResult(roomId, 'M1', 'turn-m1'))
  await settle()

  assert.equal(deferredTurns.length, 3)
  assert.equal(deferredTurns[2].args.text, 'M2')
  assert.deepEqual(ephemeral.queuedOf(roomId).map((m) => m.text), ['M3'])

  deferredTurns[2].resolve(makeTurnResult(roomId, 'M2', 'turn-m2'))
  await settle()
  deferredTurns[3].resolve(makeTurnResult(roomId, 'M3', 'turn-m3'))
  await settle()
  assert.equal(ephemeral.queuedOf(roomId).length, 0)
  assert.equal(ephemeral.pendingOf(roomId), undefined)
})

test('ordem 2: promise de T0 antes do evento turn-finished atrasado com turnId não puxa M2', async () => {
  const ephemeral = useEphemeral()
  const roomId = 'room-order-2'
  deferredTurns.length = 0

  const t0Promise = ephemeral.sendTurn(roomId, 'T0', undefined, TARGET)
  ephemeral.enqueueMessage(roomId, 'M1', TARGET)
  ephemeral.enqueueMessage(roomId, 'M2', TARGET)

  // Promise de T0 resolve primeiro -> inicia M1.
  deferredTurns[0].resolve(makeTurnResult(roomId, 'T0', 'turn-inv-0'))
  await t0Promise
  await settle()

  assert.equal(deferredTurns.length, 2)
  assert.equal(deferredTurns[1].args.text, 'M1')
  assert.deepEqual(ephemeral.queuedOf(roomId).map((m) => m.text), ['M2'])

  // Evento atrasado de turn-inv-0 chega durante M1 -> deve ser ignorado.
  emitEvent('ephemeral:turn-finished', { roomId, turnId: 'turn-inv-0', error: null, interrupted: null })
  await settle()

  assert.equal(deferredTurns.length, 2)
  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M1')
  assert.deepEqual(ephemeral.queuedOf(roomId).map((m) => m.text), ['M2'])

  deferredTurns[1].resolve(makeTurnResult(roomId, 'M1', 'turn-inv-1'))
  await settle()
  deferredTurns[2].resolve(makeTurnResult(roomId, 'M2', 'turn-inv-2'))
  await settle()
})

test('sendQueuedNow com steering entregue durante fim de turno não duplica envio', async () => {
  const ephemeral = useEphemeral()
  const roomId = 'room-steer'
  deferredTurns.length = 0
  steerDeferred = null

  const t0Promise = ephemeral.sendTurn(roomId, 'T0', undefined, TARGET)
  ephemeral.enqueueMessage(roomId, 'M1', TARGET)
  const [m1] = ephemeral.queuedOf(roomId)

  const steerPromise = ephemeral.sendQueuedNow(roomId, m1.id)
  assert.ok(steerDeferred)

  // Turno termina enquanto steering está em voo -> drainQueue NÃO pode puxar M1 (está em steering).
  emitEvent('ephemeral:turn-finished', { roomId, turnId: 'turn-steer-0', error: null, interrupted: null })
  deferredTurns[0].resolve(makeTurnResult(roomId, 'T0', 'turn-steer-0'))
  await t0Promise
  await settle()

  assert.equal(deferredTurns.length, 1)

  // Steering confirma delivered: true -> remove M1 sem disparar send_ephemeral_turn duplicado.
  steerDeferred.resolve({
    delivered: true,
    targetAgentId: 'ember',
    targetAgentName: 'Ember',
    userMessage: makeTurnResult(roomId, 'M1', 'turn-steer-0').userMessage,
  })
  assert.equal(await steerPromise, true)
  await settle()

  assert.equal(ephemeral.queuedOf(roomId).length, 0)
  assert.equal(deferredTurns.length, 1)
})

test('useRequests remove da fila/SQLite ao iniciar envio, bloqueia edit/remove em voo e calcula ahead sem dupla contagem', async () => {
  const requests = useRequests()
  const feed = useFeed()
  feed.pausesLoaded = true
  useConnection().confirmOnline = async () => true
  await requests.load()

  const PROJECT_ID = 7
  busy.delete('vexa')
  sendRequestDeferred = deferred()
  calls.length = 0

  let aheadSecond = null
  let settledCount = 0
  await requests.send('primeira', 'vexa', {
    projectId: PROJECT_ID,
    userAuthored: true,
    onSettled: () => {
      settledCount += 1
    },
  })
  await settle()

  // send_request ainda está aberto, mas a primeira já saiu da fila e do SQLite ao começar o envio.
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
  assert.ok(calls.some((c) => c.command === 'remove_queued_request'))

  // Segunda mensagem enquanto primeira ainda está em voo -> ahead = 1 (não 2).
  busy.add('vexa')
  await requests.send('segunda', 'vexa', {
    projectId: PROJECT_ID,
    userAuthored: true,
    onEnqueued: (info) => {
      aheadSecond = info.ahead
    },
  })
  await settle()
  assert.equal(aheadSecond, 1)

  const [pending] = requests.queuedFor('vexa', PROJECT_ID)
  assert.ok(pending)

  // sendNow remove imediatamente da fila/SQLite; enquanto dispatch está aberto, edit/remove são no-op.
  requests.sendNow(pending.id)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
  assert.equal(requests.startEdit(pending.id), false)
  assert.equal(requests.saveEdit(pending.id, 'alterada'), false)
  requests.removeQueued(pending.id)
  assert.equal(settledCount, 0)

  sendRequestDeferred.resolve('queued')
  sendRequestDeferred = null
  await settle()
})

test('useEphemeral não sobrescreve erro quando promise atrasada de T0 resolve com erro ou rejeita após M1 iniciar', async () => {
  const ephemeral = useEphemeral()
  const roomId = 'room-stale-error'
  deferredTurns.length = 0

  // Cenário A: promise atrasada resolve com result.error depois que M1 já está ativo.
  const t0Promise = ephemeral.sendTurn(roomId, 'T0', undefined, TARGET)
  ephemeral.enqueueMessage(roomId, 'M1', TARGET)

  emitEvent('ephemeral:turn-finished', { roomId, turnId: 'turn-err-0', error: null, interrupted: null })
  await settle()

  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M1')
  assert.equal(ephemeral.errorOf(roomId), null)

  deferredTurns[0].resolve({ ...makeTurnResult(roomId, 'T0', 'turn-err-0'), error: 'erro atrasado de T0' })
  await t0Promise
  await settle()

  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M1')
  assert.equal(ephemeral.errorOf(roomId), null)

  // Cenário B: promise atrasada de M1 rejeita depois que M2 já iniciou.
  ephemeral.enqueueMessage(roomId, 'M2', TARGET)
  emitEvent('ephemeral:turn-finished', { roomId, turnId: 'turn-err-1', error: null, interrupted: null })
  await settle()

  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M2')
  deferredTurns[1].reject(new Error('falha atrasada de M1'))
  await settle()

  assert.equal(ephemeral.pendingOf(roomId)?.text, 'M2')
  assert.equal(ephemeral.errorOf(roomId), null)

  deferredTurns[2].resolve(makeTurnResult(roomId, 'M2', 'turn-err-2'))
  await settle()
  assert.equal(ephemeral.pendingOf(roomId), undefined)
})

test('submitRoomTurn isola falha de persistRoom e não apaga turno 2 drenado quando sendTurn rejeita', async () => {
  const ephemeral = useEphemeral()
  const workHub = useWorkHub()
  const originalPersistRoom = workHub.persistRoom
  const room = {
    id: 'room-submit-race',
    kind: 'chat',
    title: 'Teste',
    projectId: null,
    members: [],
    instructions: '',
    autoCleanupHours: null,
    isTemporary: false,
    providerId: 'claude',
    model: 'sonnet',
    reasoningEffort: null,
    createdAt: 0,
    lastActivityAt: 0,
  }

  try {
    // 1. Falha antes de sendTurn (persistRoom): limpa pending do runId e registra erro.
    workHub.persistRoom = async () => {
      throw new Error('falha ao persistir')
    }
    const persistedOk = await submitRoomTurn({ room, text: 'T-fail', target: TARGET, options: {} })
    assert.equal(persistedOk, false)
    assert.equal(ephemeral.pendingOf(room.id), undefined)
    assert.match(ephemeral.errorOf(room.id) ?? '', /falha ao persistir/)

    // 2. Falha atrasada em sendTurn após turno 2 já ter sido drenado: não apaga turno 2 nem sobrescreve erro.
    deferredTurns.length = 0
    workHub.persistRoom = async (r) => r.id
    const t1Promise = submitRoomTurn({ room, text: 'T1', target: TARGET, options: {} })
    await settle()
    ephemeral.enqueueMessage(room.id, 'T2', TARGET)

    emitEvent('ephemeral:turn-finished', { roomId: room.id, turnId: 'turn-sub-1', error: null, interrupted: null })
    await settle()
    assert.equal(ephemeral.pendingOf(room.id)?.text, 'T2')

    deferredTurns[0].reject(new Error('rejeição atrasada de T1'))
    assert.equal(await t1Promise, false)
    await settle()

    assert.equal(ephemeral.pendingOf(room.id)?.text, 'T2')
    assert.equal(ephemeral.errorOf(room.id), null)

    deferredTurns[1].resolve(makeTurnResult(room.id, 'T2', 'turn-sub-2'))
    await settle()
    assert.equal(ephemeral.pendingOf(room.id), undefined)
  } finally {
    workHub.persistRoom = originalPersistRoom
  }
})
