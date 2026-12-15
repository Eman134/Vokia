// Validação de tarefas ativas para Keep Awake (agentes do feed + terminais de agentes PTY)
// Execução: cd desktop && node tests/awake-tasks-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)

const { isRunningAgentPtySession, hasActiveAwakeTasks } = jiti('../src/features/awake/awakeTasks.ts')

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

test('isRunningAgentPtySession identifica apenas sessões vivas que não são shell', () => {
  assert.equal(isRunningAgentPtySession({ alive: true, providerId: 'claude' }), true)
  assert.equal(isRunningAgentPtySession({ alive: true, providerId: 'codex' }), true)
  assert.equal(isRunningAgentPtySession({ alive: true, providerId: 'shell' }), false)
  assert.equal(isRunningAgentPtySession({ alive: false, providerId: 'claude' }), false)
  assert.equal(isRunningAgentPtySession({ alive: true, providerId: '  ' }), false)
})

test('hasActiveAwakeTasks retorna false sem agentes pendentes nem terminais de agente vivos', () => {
  assert.equal(
    hasActiveAwakeTasks({
      pendingAgentCount: 0,
      ptySessions: [
        { alive: true, providerId: 'shell' },
        { alive: false, providerId: 'claude' },
      ],
    }),
    false,
  )
})

test('hasActiveAwakeTasks retorna true quando há agente vivo na página Terminals', () => {
  assert.equal(
    hasActiveAwakeTasks({
      pendingAgentCount: 0,
      ptySessions: [
        { alive: true, providerId: 'shell' },
        { alive: true, providerId: 'opencode' },
      ],
    }),
    true,
  )
})

test('hasActiveAwakeTasks retorna true quando há agentes pendentes no feed mesmo sem terminais', () => {
  assert.equal(
    hasActiveAwakeTasks({
      pendingAgentCount: 1,
      ptySessions: [],
    }),
    true,
  )
})

const failed = results.filter((r) => !r.passed)
if (failed.length > 0) {
  process.exit(1)
}
