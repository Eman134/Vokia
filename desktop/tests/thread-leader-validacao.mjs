import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { screenDestination, screenPlaceholder } = jiti('../src/features/team/screenRecipient.ts')
const { resolveExecutionAgent } = jiti('../src/features/backlog/useRunItem.ts')

const THREAD = { kind: 'thread', itemId: 'T9' }
const ROSTER = ['ember', 'axiom', 'vexa', 'kairo']
const nameOf = (agent) => agent.charAt(0).toUpperCase() + agent.slice(1)
const snapshot = {
  settings: { leaderAgent: 'axiom' },
  teams: [{ id: 'front', leaderAgent: 'vexa' }],
  placements: [{ agentId: 'kairo', teamId: 'front' }],
}

test('mensagem na thread vai ao responsável vinculado do card, não ao líder global nem ao Ember', () => {
  const leader = resolveExecutionAgent({ id: 'T9', who: 'kairo' }, undefined, snapshot)
  assert.equal(leader, 'kairo')
  assert.deepEqual(screenDestination('conversas', THREAD, [], ROSTER, null, leader), {
    to: 'kairo',
    channelId: null,
    itemId: 'T9',
  })
  const teamLeader = resolveExecutionAgent({ id: 'T9', who: 'kairo', executionStyle: 'team' }, undefined, snapshot)
  assert.equal(teamLeader, 'vexa')
})

test('menção explícita e agente fixado na tela vencem o líder do card', () => {
  assert.equal(screenDestination('conversas', THREAD, [], ROSTER, 'kairo', 'vexa').to, 'kairo')
  assert.equal(screenDestination('conversas', { ...THREAD, agent: 'axiom' }, [], ROSTER, null, 'vexa').to, 'axiom')
})

test('placeholder da thread nomeia o líder do card', () => {
  assert.equal(
    screenPlaceholder('conversas', THREAD, nameOf, [], ROSTER, 'Login', null, 'vexa'),
    screenPlaceholder('conversas', { ...THREAD, agent: 'vexa' }, nameOf, [], ROSTER, 'Login'),
  )
  assert.match(screenPlaceholder('conversas', THREAD, nameOf, [], ROSTER, 'Login', null, 'vexa'), /Vexa/)
})
