// Card vivo de execução: o que sai da conversa para o card e onde o card entra na thread.
// Execução: cd desktop && node tests/task-card-timeline-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { buildTimeline, executionExtras, partitionThread } = jiti('../src/features/team/timeline.ts')
const { sentRunCards } = jiti('../src/features/team/conversation/useThreadRunCards.ts')
const { updateSentence } = jiti('../src/features/team/taskCard/taskRunSentence.ts')

const results = []

function test(name, fn) {
  try {
    fn()
    results.push({ name, passed: true })
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push({ name, passed: false, error: error.message })
    console.log(`[FALHOU] ${name}: ${error.message}`)
  }
}

const MINUTE = 60_000
const message = (from, to, text, time) => ({ type: 'message', from, to, text, time, projectId: 1, itemId: 'item-1' })
const runPrompt = (time) => message('user', 'lead', 'Execute o item "Vídeo".\n\nDetalhes', time)
const result = (time) => ({ type: 'task-result', projectId: 1, objective: 'Vídeo', concluded: true, turns: 3, agents: [], time })
const artifact = (id, createdAt) => ({ id, kind: 'documento', title: id, summary: '', itemId: 'item-1', createdAt, updatedAt: createdAt })

const first = { id: 1, startedAt: 10 * MINUTE, endedAt: 20 * MINUTE, sentAt: [10 * MINUTE] }
const second = { id: 2, startedAt: 30 * MINUTE, endedAt: null, sentAt: [30 * MINUTE] }

test('troca entre agentes, pedido de execução e resultado vão para o card da execução', () => {
  const entries = [
    runPrompt(10 * MINUTE),
    message('lead', 'writer', 'Escreva o roteiro', 11 * MINUTE),
    result(20 * MINUTE),
  ]
  const { visible, absorbed } = partitionThread(entries, [first])
  assert.equal(visible.length, 0)
  assert.equal(absorbed.get(1).length, 3)
})

test('fala do agente ao usuário e mensagem livre do usuário ficam na conversa', () => {
  const toUser = message('lead', 'user', 'Precisa de mais contexto?', 12 * MINUTE)
  const fromUser = message('user', 'lead', 'Use tom informal', 13 * MINUTE)
  const { visible, absorbed } = partitionThread([toUser, fromUser], [first])
  assert.deepEqual(visible, [toUser, fromUser])
  assert.equal(absorbed.size, 0)
})

test('conversa entre agentes fora de qualquer execução continua visível', () => {
  const before = message('lead', 'writer', 'antes', 2 * MINUTE)
  const between = message('lead', 'writer', 'entre', 25 * MINUTE)
  const { visible } = partitionThread([before, between], [first, second])
  assert.deepEqual(visible, [before, between])
})

test('cada mensagem vai para a execução cuja janela a contém; a aberta absorve o que vem depois', () => {
  const inFirst = message('lead', 'writer', 'um', 15 * MINUTE)
  const inSecond = message('lead', 'writer', 'dois', 90 * MINUTE)
  const { absorbed } = partitionThread([inFirst, inSecond], [first, second])
  assert.deepEqual(absorbed.get(1), [inFirst])
  assert.deepEqual(absorbed.get(2), [inSecond])
})

test('o resultado gravado logo após o fim da execução ainda entra no card dela', () => {
  const late = result(20 * MINUTE + 2_000)
  const { absorbed, visible } = partitionThread([late], [first])
  assert.deepEqual(absorbed.get(1), [late])
  assert.equal(visible.length, 0)
})

test('o card entra antes do pedido do usuário que abriu a execução e o artefato na hora em que foi criado', () => {
  const ask = message('user', 'lead', 'Bora fazer o vídeo', 9 * MINUTE)
  const reply = message('lead', 'user', 'Roteiro pronto', 18 * MINUTE)
  const extras = executionExtras([first], [artifact('roteiro', 15 * MINUTE)])
  const items = buildTimeline([ask, reply], false, extras)
  assert.deepEqual(
    items.map((item) => item.type),
    ['entry', 'task-run', 'artifact', 'entry'],
  )
  assert.equal(items[1].key, 'run-1-0')
})

test('extras depois da última mensagem ainda aparecem e as chaves não se repetem', () => {
  const extras = executionExtras([second], [artifact('pdf', 40 * MINUTE)])
  const items = buildTimeline([message('user', 'lead', 'oi', MINUTE)], false, extras)
  assert.deepEqual(
    items.map((item) => item.type),
    ['entry', 'task-run', 'artifact'],
  )
  assert.equal(new Set(items.map((item) => item.key)).size, items.length)
})

test('cada update entra na conversa na hora em que foi enviado, depois do que veio antes dele', () => {
  const run = { ...second, sentAt: [30 * MINUTE, 35 * MINUTE] }
  const between = message('user', 'lead', 'Use tom informal', 32 * MINUTE)
  const items = buildTimeline([between], false, executionExtras([run], []))
  assert.deepEqual(items.map((item) => item.key.startsWith('run-') ? item.key : item.type), ['run-2-0', 'entry', 'run-2-1'])
})

const face = (done, phase = 'executando') => ({
  phase,
  title: 'Vídeo',
  criteriaDone: done,
  criteriaTotal: 2,
  stages: [],
  criteria: ['Roteiro', 'Edição'].map((text, index) => ({ id: `c${index}`, text, done: index < done, blocked: false })),
})
const sentUpdate = (id, moment, done, phase) => ({ id, sentAt: id * MINUTE, agent: 'lead', moment, face: face(done, phase) })
const snapshot = (id, updates) => ({ ...updates.at(-1).face, execution: { id }, updates })

test('só o último card enviado na thread fica vivo, mesmo havendo execuções anteriores', () => {
  const sent = sentRunCards([
    snapshot(1, [sentUpdate(1, 'andamento', 0), sentUpdate(2, 'parada', 0)]),
    snapshot(2, [sentUpdate(3, 'andamento', 0)]),
  ])
  assert.deepEqual(sent.map((entry) => entry.next?.id), [2, 3, undefined])
  assert.deepEqual(sent.map((entry) => entry.previous?.id), [undefined, 1, undefined], 'nova execução não compara com a anterior')
})

test('a fala do agente diz o que mudou desde o envio anterior', () => {
  const started = sentUpdate(1, 'andamento', 0)
  assert.match(updateSentence(started, undefined), /Comecei/)
  assert.match(updateSentence(sentUpdate(1, 'andamento', 0, 'fila'), undefined), /Recebi/)
  assert.match(updateSentence(sentUpdate(2, 'andamento', 1), started), /Roteiro/)
  assert.match(updateSentence(sentUpdate(2, 'andamento', 2), started), /2 critérios/)
  assert.match(updateSentence(sentUpdate(3, 'andamento', 0), sentUpdate(2, 'pergunta', 0)), /Resposta/)
  assert.match(updateSentence(sentUpdate(3, 'andamento', 0), sentUpdate(2, 'andamento', 1)), /mudou/, 'critério desmarcado não vira critério pronto')
  assert.match(updateSentence(sentUpdate(3, 'falhou', 1), started), /Não consegui/)
})

const decisionExtra = (decisionId, agent, time) => ({
  time,
  agent,
  item: { type: 'decision', key: `decisao-${decisionId}`, decisionId },
})

test('decisão/consent criada durante o turno do agente aparece depois da mensagem dele ao usuário', () => {
  const m1 = message('ember', 'user', 'Aguarda confirmação no card nº 31', 10 * MINUTE + 15_000)
  const r1 = result(10 * MINUTE + 16_000)
  const m2 = message('ember', 'user', 'Reenviei (decisão nº 32)', 11 * MINUTE + 15_000)
  const r2 = result(11 * MINUTE + 16_000)
  const extras = [
    decisionExtra(31, 'ember', 10 * MINUTE + 10_000),
    decisionExtra(32, 'ember', 11 * MINUTE + 10_000),
  ]
  const items = buildTimeline([m1, r1, m2, r2], false, extras)
  assert.deepEqual(
    items.map((item) => (item.type === 'decision' ? `decision:${item.decisionId}` : item.entry.type)),
    ['message', 'decision:31', 'task-result', 'message', 'decision:32', 'task-result'],
  )
})

test('decisão sem mensagem do agente antes da fala do usuário permanece antes da fala do usuário', () => {
  const ask = message('user', 'ember', 'Nova pergunta', 10 * MINUTE + 20_000)
  const extras = [decisionExtra(40, 'ember', 10 * MINUTE + 10_000)]
  const items = buildTimeline([ask], false, extras)
  assert.deepEqual(
    items.map((item) => item.type),
    ['decision', 'entry'],
  )
})

test('decisão ainda aberta sem mensagem final do agente aparece ao final da linha do tempo', () => {
  const ask = message('user', 'ember', 'Atualiza o projeto', 10 * MINUTE)
  const extras = [decisionExtra(50, 'ember', 10 * MINUTE + 5_000)]
  const items = buildTimeline([ask], false, extras)
  assert.deepEqual(
    items.map((item) => item.type),
    ['entry', 'decision'],
  )
})

const failed = results.filter((r) => !r.passed)
console.log(`\n=== Resumo: ${results.length - failed.length}/${results.length} passaram ===`)
if (failed.length > 0) {
  process.exit(1)
}
