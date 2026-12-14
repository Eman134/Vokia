import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { resolveExecutionAgent } = jiti('../src/features/backlog/useRunItem.ts')
const { batchKey } = jiti('../src/features/orchestration/useOrchestration.ts')

const snapshot = {
  settings: { leaderAgent: 'axiom' },
  teams: [
    { id: 'front', leaderAgent: 'vexa' },
    { id: 'qa', leaderAgent: null },
  ],
  placements: [
    { agentId: 'vexa', teamId: 'front' },
    { agentId: 'kairo', teamId: 'front' },
    { agentId: 'sentry', teamId: 'qa' },
  ],
}

const card = (who) => ({ id: 'T9', who })

test('delegação explícita vence o dono do card e o plano', () => {
  assert.equal(resolveExecutionAgent(card('kairo'), 'gitta', snapshot, 'sentry'), 'gitta')
})

test('card com dono em auto roda pelo próprio dono e em team pelo líder do time', () => {
  assert.equal(resolveExecutionAgent(card('kairo'), undefined, snapshot, 'sentry'), 'kairo')
  assert.equal(resolveExecutionAgent({ ...card('kairo'), executionStyle: 'team' }, undefined, snapshot, 'sentry'), 'vexa')
})

test('dono sem time com líder roda pelo próprio dono', () => {
  assert.equal(resolveExecutionAgent(card('sentry'), undefined, snapshot), 'sentry')
  assert.equal(resolveExecutionAgent(card('oracle'), undefined, snapshot), 'oracle')
})

test('card sem dono usa o líder do time do autor do plano', () => {
  for (const who of ['voce', '']) {
    assert.equal(resolveExecutionAgent(card(who), undefined, snapshot, 'kairo'), 'vexa')
  }
})

test('card sem dono e plano sem time com líder cai no líder padrão da orquestração', () => {
  assert.equal(resolveExecutionAgent(card('voce'), undefined, snapshot, 'sentry'), 'axiom')
  assert.equal(resolveExecutionAgent(card('voce'), undefined, snapshot), 'axiom')
})

test('sem orquestração carregada usa o autor do plano e, sem ele, o Ember', () => {
  assert.equal(resolveExecutionAgent(card('voce'), undefined, null, 'kairo'), 'kairo')
  assert.equal(resolveExecutionAgent(card('voce'), undefined, null), 'ember')
  const blankLeader = { ...snapshot, settings: { leaderAgent: '  ' } }
  assert.equal(resolveExecutionAgent(card('voce'), undefined, blankLeader), 'ember')
})

test('placar do lote é separado por card para o mesmo líder', () => {
  const t8 = batchKey({ projectId: 1, leader: 'axiom', itemId: 'T8' })
  const t9 = batchKey({ projectId: 1, leader: 'axiom', itemId: 'T9' })
  const loose = batchKey({ projectId: 1, leader: 'axiom' })
  assert.notEqual(t8, t9)
  assert.notEqual(t8, loose)
  assert.equal(loose, batchKey({ projectId: 1, leader: 'axiom', itemId: undefined }))
  assert.notEqual(loose, batchKey({ projectId: 2, leader: 'axiom' }))
})
