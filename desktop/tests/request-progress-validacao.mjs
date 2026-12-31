// Validação do rastreio dos pedidos enviados da barra: fases, escopo da resposta e balão que não some sozinho.
// Execução: cd desktop && node tests/request-progress-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
const { nextTick } = jiti('vue')
const { afterAgentState, afterMessage, instanceFor, settleOnIdle, summarizeReply } = jiti('../src/features/balloon/requestProgress.ts')
const { useBalloons } = jiti('../src/features/balloon/useBalloons.ts')
const { REQUEST_TIMEOUT_MS } = jiti('../src/features/balloon/balloonTypes.ts')

const realSetTimeout = globalThis.setTimeout
const realClearTimeout = globalThis.clearTimeout
let now = 0
let timers = []
globalThis.setTimeout = (fn, ms) => {
  const timer = { fn, at: now + ms }
  timers.push(timer)
  return timer
}
globalThis.clearTimeout = (timer) => {
  timers = timers.filter((candidate) => candidate !== timer)
}
async function advance(ms) {
  now += ms
  for (const due of timers.filter((candidate) => candidate.at <= now)) {
    timers = timers.filter((candidate) => candidate !== due)
    due.fn()
  }
  await nextTick()
}

const request = (extra = {}) => ({ id: 1, to: 'ember', projectId: 7, phase: 'sending', ...extra })
const message = (extra = {}) => ({ type: 'message', from: 'ember', to: 'user', text: 'Feito.', time: 1, projectId: 7, ...extra })
const state = (extra = {}) => ({ type: 'agent-state', agent: 'ember', state: 'thinking', projectId: 7, ...extra })
const results = []
async function test(name, fn) {
  setActivePinia(createPinia())
  timers = []
  now = 0
  try {
    await fn()
    results.push(true)
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push(false)
    console.error(`[FALHOU] ${name}: ${error.message}`)
  }
}

await test('Enviando vira Trabalhando quando o agente do pedido começa a pensar ou espera', () => {
  assert.equal(afterAgentState(request(), state()), 'working')
  assert.equal(afterAgentState(request(), state({ state: 'waiting' })), 'working')
  assert.equal(afterAgentState(request(), state({ state: 'sending' })), 'sending')
  assert.equal(afterAgentState(request(), state({ state: 'idle' })), 'sending')
})

await test('o pedido guarda a instância que o atende, inclusive a réplica', () => {
  assert.equal(instanceFor(request(), state({ agent: 'ember-2' })), 'ember-2')
  assert.equal(instanceFor(request({ instance: 'ember-2' }), state({ agent: 'argo' })), 'ember-2')
  assert.equal(instanceFor(request(), state({ agent: 'argo' })), undefined)
  assert.equal(instanceFor(request({ itemId: 'T1' }), state({ agent: 'ember-2', itemId: 'T2' })), undefined)
})

await test('estado de outro agente ou de outro projeto não move o pedido', () => {
  assert.equal(afterAgentState(request(), state({ agent: 'argo' })), 'sending')
  assert.equal(afterAgentState(request(), state({ projectId: 8 })), 'sending')
})

await test('réplica do agente conta como o próprio agente', () => {
  assert.equal(afterAgentState(request(), state({ agent: 'ember-2' })), 'working')
  assert.equal(afterMessage(request(), message({ from: 'ember-2' }))?.phase, 'answered')
})

await test('resposta do agente ao usuário no projeto encerra o pedido com o resumo', () => {
  const done = afterMessage(request({ phase: 'working' }), message({ text: 'Criei o card T4 e deixei o plano pronto.' }))
  assert.equal(done.phase, 'answered')
  assert.equal(done.reply, 'Criei o card T4 e deixei o plano pronto.')
})

await test('mensagem entre agentes, de outro agente ou de outro projeto não encerra o pedido', () => {
  assert.equal(afterMessage(request(), message({ to: 'argo' })), null)
  assert.equal(afterMessage(request(), message({ from: 'argo' })), null)
  assert.equal(afterMessage(request(), message({ projectId: 8 })), null)
  assert.equal(afterMessage(request(), message({ from: 'user', to: 'ember' })), null)
})

await test('pedido de um card só se encerra com a resposta da thread desse card', () => {
  const scoped = request({ itemId: 'T1' })
  assert.equal(afterMessage(scoped, message({ itemId: 'T2' })), null)
  assert.equal(afterMessage(scoped, message()), null)
  assert.equal(afterMessage(scoped, message({ itemId: 'T1' }))?.phase, 'answered')
})

await test('pedido de um canal só se encerra com a resposta do canal', () => {
  const scoped = request({ channelId: 3 })
  assert.equal(afterMessage(scoped, message({ channelId: 4 })), null)
  assert.equal(afterMessage(scoped, message({ channelId: 3 }))?.phase, 'answered')
})

await test('pedido sem escopo aceita resposta numa thread de card criada por ele', () => {
  assert.equal(afterMessage(request(), message({ itemId: 'T9' }))?.phase, 'answered')
})

await test('mensagem de erro do agente marca o pedido como falho', () => {
  const failed = afterMessage(request(), message({ isError: true, text: 'Limite de uso atingido.' }))
  assert.equal(failed.phase, 'failed')
  assert.equal(failed.reply, 'Limite de uso atingido.')
})

await test('pedido já respondido ignora mensagens seguintes', () => {
  assert.equal(afterMessage(request({ phase: 'answered' }), message()), null)
  assert.equal(afterMessage(request({ phase: 'failed' }), message()), null)
})

await test('mensagem do agente no meio do turno (thinking) não encerra o pedido; só conclui ao voltar a idle', () => {
  const mid = afterMessage(
    request({ phase: 'working' }),
    message({ text: 'Trecho fechado antes do steer.' }),
    { agentStillWorking: true },
  )
  assert.equal(mid.phase, 'working')
  assert.equal(mid.pendingReply, 'Trecho fechado antes do steer.')

  const final = afterMessage(mid, message({ text: 'Trabalho concluído.' }), { agentStillWorking: true })
  assert.equal(final.phase, 'working')
  assert.equal(final.pendingReply, 'Trabalho concluído.')

  const settled = settleOnIdle(final, state({ state: 'idle' }))
  assert.equal(settled.phase, 'answered')
  assert.equal(settled.reply, 'Trabalho concluído.')
})

await test('resumo tira bloco de código, junta espaços e corta em 220 caracteres', () => {
  assert.equal(summarizeReply('Rodei:\n```\nlinha1\nlinha2\n```\nTudo   certo.'), 'Rodei: Tudo certo.')
  const long = summarizeReply('palavra '.repeat(100))
  assert.ok(long.length <= 220, String(long.length))
  assert.ok(long.endsWith('…'))
})

await test('balão fixo não some com o tempo nem ao abrir o painel; o comum some', async () => {
  const balloons = useBalloons()
  balloons.enqueue({ id: 'sticky', kind: 'request', source: 'conversa', title: 'fixo', sticky: true, actions: [] })
  balloons.enqueue({ id: 'plain', kind: 'request', source: 'conversa', title: 'comum', actions: [] })
  await advance(REQUEST_TIMEOUT_MS * 4)
  assert.deepEqual(balloons.items.map((item) => item.id), ['sticky'])
  balloons.setPanelOpen(true)
  balloons.setPanelOpen(false)
  await advance(REQUEST_TIMEOUT_MS * 4)
  assert.deepEqual(balloons.items.map((item) => item.id), ['sticky'])
  balloons.dismiss('sticky')
  assert.equal(balloons.items.length, 0)
})

globalThis.setTimeout = realSetTimeout
globalThis.clearTimeout = realClearTimeout
if (results.includes(false)) process.exit(1)
console.log('\nTodos passaram')
