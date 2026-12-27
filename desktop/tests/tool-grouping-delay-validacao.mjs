import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'
import { effectScope, nextTick, shallowRef } from 'vue'

const jiti = createJiti(import.meta.url)
const { activityRows } = jiti('../src/features/team/activitySummary.ts')
const { TOOL_GROUPING_DELAY_MS, useToolGroupingDelay } = jiti('../src/features/team/activity/useToolGroupingDelay.ts')

const CATEGORIES = ['read', 'search', 'command', 'edit']
const STEP_MS = 100

// Categorias alternadas: cada ferramenta vira uma linha própria.
const tool = (index, status = 'ok', over = {}) => ({
  callId: `c${index}`,
  name: CATEGORIES[index % CATEGORIES.length],
  category: CATEGORIES[index % CATEGORIES.length],
  target: `alvo-${index}`,
  status,
  ...over,
})
const range = (from, to) => Array.from({ length: to - from }, (_, offset) => tool(from + offset))
const rowsOf = (tools) => activityRows(tools, () => undefined, () => undefined)

function setup(t, initial) {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 })
  const tools = shallowRef(initial)
  const scope = effectScope()
  const count = scope.run(() => useToolGroupingDelay(() => tools.value, rowsOf))
  t.after(() => scope.stop())
  const show = async (next) => {
    tools.value = next
    await nextTick()
  }
  return { count, scope, show, tick: (ms) => t.mock.timers.tick(ms) }
}

test('ferramenta concluída fica visível até o delay terminar', async (t) => {
  const { count, show, tick } = setup(t, [])
  await show([...range(0, 2), tool(2, 'running')])
  await show(range(0, 3))
  assert.equal(count.value, 0)
  tick(TOOL_GROUPING_DELAY_MS - 1)
  assert.equal(count.value, 0)
  tick(1)
  assert.equal(count.value, 3)
})

test('ferramentas rápidas em sequência agrupam uma a uma, cada qual após o próprio delay', async (t) => {
  const { count, show, tick } = setup(t, [])
  const seen = []
  for (let total = 1; total <= 6; total += 1) {
    await show(range(0, total))
    seen.push(count.value)
    tick(STEP_MS)
  }
  assert.deepEqual(seen, [0, 0, 0, 0, 0, 0])
  // A terceira chegou em 2 * STEP_MS; o relógio está em 6 * STEP_MS.
  tick(TOOL_GROUPING_DELAY_MS - 4 * STEP_MS)
  assert.equal(count.value, 3)
  tick(STEP_MS)
  assert.equal(count.value, 4)
  tick(2 * STEP_MS)
  assert.equal(count.value, 6)
})

test('ferramenta em execução continua fora do grupo, por mais que demore', async (t) => {
  const { count, show, tick } = setup(t, range(0, 3))
  await show([...range(0, 3), tool(3, 'running')])
  tick(TOOL_GROUPING_DELAY_MS * 5)
  assert.equal(count.value, 3)
  await show(range(0, 4))
  assert.equal(count.value, 3)
  tick(TOOL_GROUPING_DELAY_MS)
  assert.equal(count.value, 4)
})

test('ferramenta em paralelo que termina depois das seguintes também espera o delay', async (t) => {
  const { count, show, tick } = setup(t, [])
  await show([tool(0), tool(1), tool(2), tool(3, 'running'), tool(4)])
  tick(TOOL_GROUPING_DELAY_MS * 5)
  assert.equal(count.value, 3)
  await show(range(0, 5))
  tick(TOOL_GROUPING_DELAY_MS - 1)
  assert.equal(count.value, 3)
  tick(1)
  assert.equal(count.value, 5)
})

test('linha com repetições não é dividida no meio', async (t) => {
  const read = (index) => tool(index, 'ok', { name: 'read', category: 'read' })
  const { count, show, tick } = setup(t, range(0, 4))
  await show([...range(0, 4), read(4)])
  tick(TOOL_GROUPING_DELAY_MS / 2)
  await show([...range(0, 4), read(4), read(5)])
  tick(TOOL_GROUPING_DELAY_MS / 2)
  assert.equal(count.value, 4)
  tick(TOOL_GROUPING_DELAY_MS / 2)
  assert.equal(count.value, 6)
})

test('histórico já aparece agrupado ao montar', (t) => {
  const { count } = setup(t, range(0, 5))
  assert.equal(count.value, 5)
})

test('trocar de thread agrupa o histórico novo na hora e descarta a espera anterior', async (t) => {
  const { count, show, tick } = setup(t, range(0, 3))
  await show(range(0, 4))
  assert.equal(count.value, 3)
  await show(range(20, 25))
  assert.equal(count.value, 5)
  tick(TOOL_GROUPING_DELAY_MS * 2)
  assert.equal(count.value, 5)
})

test('descartar o começo da lista mantém agrupado o que já estava', async (t) => {
  const { count, show } = setup(t, range(0, 6))
  await show(range(1, 7))
  assert.equal(count.value, 5)
})

test('desmontar cancela o timer pendente', async (t) => {
  const { count, scope, show, tick } = setup(t, range(0, 3))
  await show(range(0, 4))
  scope.stop()
  tick(TOOL_GROUPING_DELAY_MS * 2)
  assert.equal(count.value, 3)
})
