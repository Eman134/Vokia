import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { describe, it } from 'node:test'

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier.endsWith('/i18n') || specifier === '../../i18n') {
      return {
        shortCircuit: true,
        url: 'data:text/javascript,export const i18n = { global: { t: (k) => k } }',
      }
    }
    if (specifier.startsWith('./') || specifier.startsWith('../')) {
      try {
        return nextResolve(specifier, context)
      } catch {
        return nextResolve(`${specifier}.ts`, context)
      }
    }
    return nextResolve(specifier, context)
  },
})

const {
  DONE_RECENT_LIMIT,
  effectiveClosedAt,
  formatRelativeClosedAt,
  groupDoneItems,
  readDoneCollapsed,
  writeDoneCollapsed,
} = await import('../src/features/backlog/doneGrouping.ts')

function makeItem(id, overrides = {}) {
  return {
    id,
    title: `Card ${id}`,
    column: 'Done',
    origin: 'usuario',
    activities: [],
    ...overrides,
  }
}

describe('doneGrouping', () => {
  it('ordena por closedAt descendente e usa fallback para effectiveLastActivityAt', () => {
    const now = Date.UTC(2026, 11, 2, 15, 0, 0)
    const items = [
      makeItem('A', { closedAt: now - 3 * 3600_000 }),
      makeItem('B', { closedAt: null, lastActivityAt: now - 1 * 3600_000 }),
      makeItem('C', { closedAt: now - 2 * 3600_000 }),
    ]

    assert.equal(effectiveClosedAt(items[1]), now - 1 * 3600_000)

    const result = groupDoneItems(items, now)
    assert.deepEqual(
      result.groups[0].items.map((item) => item.id),
      ['B', 'C', 'A'],
    )
  })

  it('classifica em Hoje, Esta semana e Anteriores (recolhido por padrão)', () => {
    const now = new Date(2026, 11, 2, 15, 0, 0).getTime()
    const startOfToday = new Date(2026, 11, 2, 0, 0, 0).getTime()
    const items = [
      makeItem('hoje', { closedAt: startOfToday + 60_000 }),
      makeItem('semana', { closedAt: startOfToday - 2 * 24 * 3600_000 }),
      makeItem('antigo', { closedAt: now - 10 * 24 * 3600_000 }),
    ]

    const result = groupDoneItems(items, now)
    assert.deepEqual(
      result.groups.map((g) => g.key),
      ['today', 'week', 'older'],
    )
    assert.equal(result.groups[0].defaultCollapsed, false)
    assert.equal(result.groups[1].defaultCollapsed, false)
    assert.equal(result.groups[2].defaultCollapsed, true)
    assert.equal(result.groups[2].label, 'Anteriores (1)')
  })

  it('limita aos 10 mais recentes preservando totalCount e hiddenCount', () => {
    const now = Date.UTC(2026, 11, 2, 15, 0, 0)
    const items = Array.from({ length: 13 }, (_, idx) =>
      makeItem(`D${idx + 1}`, { closedAt: now - idx * 60_000 }),
    )

    const limited = groupDoneItems(items, now, false)
    assert.equal(limited.totalCount, 13)
    assert.equal(limited.visibleCount, DONE_RECENT_LIMIT)
    assert.equal(limited.hiddenCount, 3)
    assert.equal(limited.hasMore, true)

    const all = groupDoneItems(items, now, true)
    assert.equal(all.visibleCount, 13)
    assert.equal(all.hiddenCount, 0)
    assert.equal(all.hasMore, false)
  })

  it('formata tempo relativo corretamente ("agora", "há 2h", "ontem")', () => {
    const now = Date.UTC(2026, 11, 2, 15, 0, 0)
    assert.equal(formatRelativeClosedAt(now - 20_000, now), 'agora')
    assert.equal(formatRelativeClosedAt(now - 2 * 3600_000, now), 'há 2h')
    assert.equal(formatRelativeClosedAt(now - 30 * 3600_000, now), 'ontem')
  })

  it('persiste estado recolhido por projeto em localStorage', () => {
    const store = new Map()
    globalThis.localStorage = {
      getItem: (key) => (store.has(key) ? store.get(key) : null),
      setItem: (key, value) => store.set(key, String(value)),
    }

    assert.equal(readDoneCollapsed(42), false)
    writeDoneCollapsed(42, true)
    assert.equal(readDoneCollapsed(42), true)
    assert.equal(readDoneCollapsed(99), false)
  })
})
