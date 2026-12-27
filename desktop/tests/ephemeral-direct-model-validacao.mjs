// Falhas cobertas: thread de modelo direto sendo roteada para agente do Vokia via @mencao e bloco de anexos com instrucao de delegacao.
// Execucao: cd desktop && node --import ./tests/setup-locale.mjs --test tests/ephemeral-direct-model-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { isDirectProviderRoom, roomProviderLabel, roomTurnTarget } = jiti(
  '../src/features/workHub/ephemeral/roomTurnTarget.ts',
)
const {
  ATTACHMENTS_FOOTER,
  ATTACHMENTS_FOOTER_DIRECT,
  formatAttachmentsBlock,
  splitAttachments,
} = jiti('../src/features/attachments/attachmentBlock.ts')

function makeRoom(overrides = {}) {
  return {
    id: 'r1',
    kind: 'chat',
    title: 'Nova thread',
    projectId: null,
    members: [],
    instructions: '',
    autoCleanupHours: null,
    createdAt: 0,
    lastActivityAt: 0,
    isTemporary: false,
    providerId: 'claude',
    model: 'opus',
    reasoningEffort: 'medium',
    ...overrides,
  }
}

const fakeRoster = {
  agents: [
    { id: 'argo', name: 'Argo', cli: 'claude', model: 'sonnet', role: 'Architect' },
    { id: 'ember', name: 'Ember', cli: 'claude', model: 'sonnet', role: 'Coordinator' },
  ],
  nameOf: (id) => (id === 'argo' ? 'Argo' : id === 'ember' ? 'Ember' : ''),
}

test('identifica thread direta quando nao ha membros', () => {
  assert.equal(isDirectProviderRoom(makeRoom()), true)
  assert.equal(isDirectProviderRoom(makeRoom({ members: [{ agentId: 'ember' }] })), false)
})

test('em modo direto ignora @mencoes de agentes do Vokia e mantem provedor e modelo', () => {
  const target = roomTurnTarget('@Argo analisa isso', makeRoom(), fakeRoster)
  assert.deepEqual(target, {
    targetAgentId: 'claude',
    targetAgentName: 'Claude',
    providerId: 'claude',
    model: 'opus',
  })
})

test('em thread com membros continua respeitando @mencao explicita', () => {
  const room = makeRoom({ members: [{ agentId: 'ember', agentName: 'Ember' }] })
  const target = roomTurnTarget('@Argo analisa isso', room, fakeRoster)
  assert.equal(target.targetAgentId, 'argo')
  assert.equal(target.targetAgentName, 'Argo')
})

test('formata o nome do provedor sem perder custom providers', () => {
  assert.equal(roomProviderLabel('claude'), 'Claude')
  assert.equal(roomProviderLabel('codex'), 'Codex')
  assert.equal(roomProviderLabel('custom-cli'), 'custom-cli')
})

test('bloco de anexos em modo direto omite instrucao de delegacao e continua sendo parseado', () => {
  const block = formatAttachmentsBlock(
    [{ name: 'image.png', kind: 'image', size: 2048, path: 'C:/tmp/image.png' }],
    { directProvider: true },
  )
  assert.ok(block.endsWith(ATTACHMENTS_FOOTER_DIRECT))
  assert.ok(!block.includes('Ao delegar'))
  const parsed = splitAttachments(`Veja a imagem\n\n${block}`)
  assert.equal(parsed.text, 'Veja a imagem')
  assert.equal(parsed.attachments.length, 1)
  assert.equal(parsed.attachments[0].name, 'image.png')

  const agentBlock = formatAttachmentsBlock([
    { name: 'image.png', kind: 'image', size: 2048, path: 'C:/tmp/image.png' },
  ])
  assert.ok(agentBlock.endsWith(ATTACHMENTS_FOOTER))
})

test('em thread com membros o provedor e o modelo vem do mesmo agente', () => {
  const roster = {
    agents: [{ id: 'ember', name: 'Ember', cli: 'antigravity', model: 'gemini-helium-medium' }],
    nameOf: () => 'Ember',
  }
  const room = makeRoom({ members: [{ agentId: 'ember', agentName: 'Ember' }], providerId: 'claude', model: null })
  const target = roomTurnTarget('analisa isso', room, roster)
  assert.deepEqual([target.providerId, target.model], ['antigravity', 'gemini-helium-medium'])
  const fixed = roomTurnTarget('analisa isso', { ...room, model: 'opus' }, roster)
  assert.deepEqual([fixed.providerId, fixed.model], ['claude', 'opus'])
})
