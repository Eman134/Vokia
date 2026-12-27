// Validação do modelo unificado de turnos ativos (projetos + threads livres).
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { dedupeActiveAgents, pickPrimaryStepLabel } = jiti('../src/features/team/activeTurnsModel.ts')

test('dedupeActiveAgents combina agentes de projeto e efêmeros sem duplicar e usa perfil do roster quando existe', () => {
  const turns = [
    {
      key: '1:ember',
      kind: 'project',
      agentId: 'ember',
      agentName: 'Ember',
      projectId: 1,
      itemId: null,
      channelId: 0,
      roomId: null,
      stepLabel: 'Lendo arquivo',
      state: 'thinking',
    },
    {
      key: 'room:eph-1:ember',
      kind: 'ephemeral',
      agentId: 'ember',
      agentName: 'Ember',
      projectId: null,
      itemId: null,
      channelId: null,
      roomId: 'eph-1',
      stepLabel: 'Rodando biome',
      state: 'thinking',
    },
    {
      key: 'room:eph-2:claude',
      kind: 'ephemeral',
      agentId: 'claude',
      agentName: 'Claude',
      projectId: null,
      itemId: null,
      channelId: null,
      roomId: 'eph-2',
      stepLabel: 'Respondendo…',
      state: 'thinking',
    },
  ]

  const roster = {
    ember: { id: 'ember', name: 'Ember Tech Lead' },
  }
  const agents = dedupeActiveAgents(turns, (id) => roster[id])
  assert.deepEqual(
    agents.map((a) => ({ id: a.id, name: a.name })),
    [
      { id: 'ember', name: 'Ember Tech Lead' },
      { id: 'claude', name: 'Claude' },
    ],
  )
})

test('pickPrimaryStepLabel prioriza turnos thinking/sending sobre waiting', () => {
  const turns = [
    {
      key: '1:argo',
      kind: 'project',
      agentId: 'argo',
      agentName: 'Argo',
      projectId: 1,
      itemId: 'T1',
      channelId: null,
      roomId: null,
      stepLabel: 'Aguardando aprovação',
      state: 'waiting',
    },
    {
      key: 'room:eph-1:claude',
      kind: 'ephemeral',
      agentId: 'claude',
      agentName: 'Claude',
      projectId: null,
      itemId: null,
      channelId: null,
      roomId: 'eph-1',
      stepLabel: 'Rodando biome',
      state: 'thinking',
    },
  ]

  assert.equal(pickPrimaryStepLabel(turns), 'Rodando biome')
  assert.equal(pickPrimaryStepLabel([turns[0]]), 'Aguardando aprovação')
  assert.equal(pickPrimaryStepLabel([]), undefined)
})

test('turnsByAgent agrupa por agente, prefere o turno que trabalha e deixa quem só espera por baixo', () => {
  const turn = (key, agentId, state) => ({ key, agentId, state })
  const grouped = jiti('../src/features/team/activeTurnsModel.ts').turnsByAgent([
    turn('1:lumen', 'lumen', 'waiting'),
    turn('room:a:argo', 'argo', 'thinking'),
    turn('room:b:lumen', 'lumen', 'sending'),
    turn('2:ember', 'ember', 'waiting'),
  ])
  assert.deepEqual(grouped.map((entry) => entry.key), ['2:ember', 'room:b:lumen', 'room:a:argo'])
})
