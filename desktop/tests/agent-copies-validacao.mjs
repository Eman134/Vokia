// Validação do card item-11: cópias de agentes e separação de conversa por instância
// Execução: cd desktop && node tests/agent-copies-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)

const { replicaOf, worktreeFolder } = jiti('../src/features/team/agentCopies.ts')
const { screenEntries } = jiti('../src/features/team/timeline.ts')

console.log('=== Iniciando Validação de Cópias de Agentes (item-11) ===\n')

const results = []

function test(name, fn) {
  try {
    fn()
    results.push({ name, passed: true })
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push({ name, passed: false, error: error.message })
    console.error(`[FALHOU] ${name}: ${error.message}`)
  }
}

test('replicaOf e worktreeFolder extraem base, número e pasta', () => {
  assert.deepEqual(replicaOf('vexa-2'), { base: 'vexa', number: 2 })
  assert.deepEqual(replicaOf('kairo-10'), { base: 'kairo', number: 10 })
  assert.equal(replicaOf('vexa'), null)
  assert.equal(worktreeFolder('C:\\Users\\Kayke\\worktrees\\1\\item-11'), 'item-11')
  assert.equal(worktreeFolder('/tmp/wt/pix-qr/'), 'pix-qr')
})

test('a cópia fala no canal ou card em que foi chamada, sem tela própria', () => {
  const feed = [
    { type: 'message', from: 'vexa-2', to: 'user', text: 'No canal', time: 1, projectId: 1, channelId: 9 },
    { type: 'message', from: 'vexa-2', to: 'user', text: 'No card', time: 2, projectId: 1, itemId: 'item-11' },
    { type: 'message', from: 'vexa-2', to: 'user', text: 'Sem origem', time: 3, projectId: 1 },
    { type: 'permission-result', agent: 'vexa-2', detail: 'npm test', outcome: 'allowed', time: 4, channelId: 9 },
    { type: 'permission-result', agent: 'vexa-2', detail: 'git status', outcome: 'allowed', time: 5, itemId: 'item-11' },
  ]
  const channels = [{ id: 9, name: 'front', members: ['vexa'] }]
  const timesOn = (screen) => screenEntries(feed, screen, channels).map((entry) => entry.time)

  assert.deepEqual(timesOn({ kind: 'channel', channel: 9 }), [1, 4])
  assert.deepEqual(timesOn({ kind: 'thread', itemId: 'item-11' }), [2, 5])
  assert.deepEqual(timesOn({ kind: 'channel', channel: 'geral' }), [3])
})

const failed = results.filter((r) => !r.passed).length
console.log(`\nResumo: ${results.length - failed}/${results.length} testes passaram.`)
if (failed > 0) process.exit(1)
