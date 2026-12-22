// Validação do card item-126: canal #triagem
// Execução: cd desktop && node tests/triage-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { screenEntries } = jiti('../src/features/team/timeline.ts')

console.log('=== Iniciando Validação de Triagem (item-126) ===\n')

let failed = 0

function test(name, fn) {
  try {
    fn()
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    failed += 1
    console.error(`[FALHOU] ${name}: ${error.message}`)
  }
}

const CHANNELS = [{ id: 7, name: 'dev', members: ['kairo', 'vexa'] }]
const TRIAGING = new Set(['item-1'])
const msg = (from, to, time, extra = {}) => ({ type: 'message', from, to, text: 't', time, projectId: 1, ...extra })

const FEED = [
  msg('ember', 'user', 10, { channelId: 0 }),
  msg('ember', 'user', 15),
  msg('kairo', 'vexa', 20, { channelId: 7 }),
  msg('axiom', 'sentry', 30, { itemId: 'item-1' }),
  msg('kairo', 'vexa', 40, { itemId: 'item-2' }),
  { type: 'task-result', projectId: 1, objective: 'o', concluded: true, turns: 1, agents: ['axiom'], time: 50, itemId: 'item-1' },
]

test('screenEntries triage mostra só cards em triagem', () => {
  const entries = screenEntries(FEED, { kind: 'triage' }, CHANNELS, undefined, TRIAGING)
  assert.deepEqual(entries.map((e) => e.time), [30, 50])
})

test('screenEntries triage sem cards em triagem fica vazio', () => {
  assert.equal(screenEntries(FEED, { kind: 'triage' }, CHANNELS).length, 0)
})

console.log(failed === 0 ? '\nTodos os testes passaram.' : `\n${failed} teste(s) falharam.`)
process.exit(failed === 0 ? 0 : 1)
