import test from 'node:test'
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { buildRunPrompt, isTeamLeader, resolveExecutionAgent } = jiti('../src/features/backlog/useRunItem.ts')
const { buildPlanPrompt } = jiti('../src/features/backlog/planProposal.ts')
const { buildTriagePrompt } = jiti('../src/features/backlog/triagePrompt.ts')

const snapshot = {
  settings: { leaderAgent: 'axiom', enforce: true, humanGate: 'fim', worktreePolicy: 'paralelo' },
  teams: [{ id: 'eng', name: 'Engenharia', leaderAgent: 'axiom', instructions: '' }],
  layers: [{ id: 'dev', name: 'Dev', kind: 'implementar', position: 0, instructions: '' }],
  placements: [
    { id: 1, teamId: 'eng', layerId: 'dev', agentId: 'axiom', instructions: '' },
    { id: 2, teamId: 'eng', layerId: 'dev', agentId: 'vexa', instructions: '' },
  ],
  edges: [],
  taskStages: [],
}

function makeItem(overrides = {}) {
  return {
    id: 'card-1',
    title: 'Implementar modo solo',
    type: 'task',
    state: 'vinculado',
    who: 'vexa',
    by: 'voce',
    origin: 'usuario',
    tags: [],
    branch: null,
    worktreePath: null,
    ...overrides,
  }
}

test('resolveExecutionAgent respeita modo solo sem redirecionar para o líder do time', () => {
  const soloItem = makeItem({ who: 'vexa', executionStyle: 'solo' })
  assert.equal(resolveExecutionAgent(soloItem, undefined, snapshot), 'vexa')

  const teamItem = makeItem({ who: 'vexa', executionStyle: 'team' })
  assert.equal(resolveExecutionAgent(teamItem, undefined, snapshot), 'axiom')

  const autoItem = makeItem({ who: 'vexa', executionStyle: null })
  assert.equal(resolveExecutionAgent(autoItem, undefined, snapshot), 'axiom')
})

test('isTeamLeader identifica líder de time com pares e retorna false para membro comum', () => {
  assert.equal(isTeamLeader(snapshot, 'axiom'), true)
  assert.equal(isTeamLeader(snapshot, 'vexa'), false)
  assert.equal(isTeamLeader(null, 'axiom'), false)
})

test('buildRunPrompt injeta instruções adequadas para solo, team e decisão do líder', () => {
  const soloPrompt = buildRunPrompt(makeItem({ executionStyle: 'solo' }), '')
  assert.match(soloPrompt, /Ponta a ponta/)
  assert.match(soloPrompt, /observadores\/revisores/)

  const teamPrompt = buildRunPrompt(makeItem({ executionStyle: 'team' }), '')
  assert.match(teamPrompt, /Modo de execução: Time/)

  const undecidedLeaderPrompt = buildRunPrompt(makeItem({ executionStyle: null }), '', {
    agentIsLeader: true,
  })
  assert.match(undecidedLeaderPrompt, /request_decision/)
  assert.match(undecidedLeaderPrompt, /Seguir com o time/)
  assert.match(undecidedLeaderPrompt, /Executar de ponta a ponta/)
})

test('buildPlanPrompt e buildTriagePrompt refletem modo de execução e decisão automática', () => {
  const soloPlan = buildPlanPrompt(makeItem({ executionStyle: 'solo' }), 'completo', 'medio')
  assert.match(soloPlan, /Ponta a ponta/)
  assert.match(soloPlan, /observadores\/revisores/)

  const autoPlan = buildPlanPrompt(makeItem({ executionStyle: null }), 'completo', 'medio')
  assert.match(autoPlan, /request_decision/)

  const agents = [
    { id: 'axiom', name: 'Axiom', role: 'Tech Lead', extraInstructions: '' },
    { id: 'vexa', name: 'Vexa', role: 'Dev', extraInstructions: '' },
  ]
  const soloTriage = buildTriagePrompt(makeItem({ who: 'voce', executionStyle: 'solo' }), snapshot, agents, [])
  assert.match(soloTriage, /PONTA A PONTA/)
  const autoTriage = buildTriagePrompt(makeItem({ who: 'voce', executionStyle: null }), snapshot, agents, [])
  assert.match(autoTriage, /request_decision/)
})
