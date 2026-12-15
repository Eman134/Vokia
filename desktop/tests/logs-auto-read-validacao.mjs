// Validação: ações/cliques em decisões e popups marcam automaticamente o item como lido em useLogs
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/logs-auto-read-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
const { useLogs } = jiti('../src/features/team/useLogs.ts')
const { useBalloons } = jiti('../src/features/balloon/useBalloons.ts')

const results = []

async function test(name, fn) {
  setActivePinia(createPinia())
  try {
    await fn({ logs: useLogs(), balloons: useBalloons() })
    results.push({ name, passed: true })
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push({ name, passed: false, error: error.message })
    console.error(`[FALHOU] ${name}: ${error.message}`)
  }
}

await test('recordDecisionAnswer marca a decisão correspondente como lida', ({ logs }) => {
  logs.recordDecision({
    id: 42,
    projectId: null,
    agent: 'kairo',
    kind: 'escolha',
    title: 'Escolher estratégia',
    detail: 'Detalhe',
    options: ['A', 'B'],
    createdAt: Date.now(),
  })

  assert.equal(logs.isRead('decision:42'), false)
  logs.recordDecisionAnswer(42, 'A')
  assert.equal(logs.isRead('decision:42'), true)
})

await test('clicar em opção de popup (act) marca o popup como lido', async ({ logs, balloons }) => {
  let ran = false
  balloons.enqueue({
    id: 'usage-75',
    kind: 'request',
    source: 'uso do plano',
    title: '75%',
    text: 'Ativar modo econômico?',
    actions: [
      {
        id: 'enable',
        label: 'Ativar',
        primary: true,
        run: () => {
          ran = true
        },
      },
    ],
  })

  assert.equal(logs.isRead('popup:usage-75'), false)
  await balloons.act('usage-75', 'enable')
  assert.equal(ran, true)
  assert.equal(logs.isRead('popup:usage-75'), true)
})

await test('markPopupRead marca popup como lido ao clicar na informação', ({ logs, balloons }) => {
  balloons.enqueue({
    id: 'info-1',
    kind: 'alert',
    source: 'conversa',
    title: 'Aviso',
    actions: [],
  })

  assert.equal(logs.isRead('popup:info-1'), false)
  balloons.markPopupRead('info-1')
  assert.equal(logs.isRead('popup:info-1'), true)
})

const failed = results.filter((r) => !r.passed)
if (failed.length > 0) {
  process.exit(1)
}
