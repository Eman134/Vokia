import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { sortTriageItems } = jiti('../src/features/backlog/triageOrder.ts')

test('sortTriageItems mantém a triagem mais recente embaixo', () => {
  const items = [
    { id: 'item-3', state: 'proposto', lastActivityAt: 100 },
    { id: 'item-1', state: 'gerando', lastActivityAt: 300 },
    { id: 'item-2', state: 'triagem', lastActivityAt: 200 },
  ]
  const ordered = sortTriageItems(items, [])
  assert.deepEqual(
    ordered.map((item) => item.id),
    ['item-3', 'item-2', 'item-1'],
  )
})

test('sortTriageItems considera mensagens recentes do feed mesmo quando lastActivityAt está desatualizado', () => {
  const items = [
    { id: 'item-a', state: 'proposto', lastActivityAt: 500 },
    { id: 'item-b', state: 'gerando', lastActivityAt: 100 },
  ]
  const entries = [
    { itemId: 'item-b', time: 900 },
    { itemId: 'item-a', time: 400 },
  ]
  const ordered = sortTriageItems(items, entries)
  assert.deepEqual(
    ordered.map((item) => item.id),
    ['item-a', 'item-b'],
  )
})
