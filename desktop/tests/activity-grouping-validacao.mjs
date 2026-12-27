import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { activityRows, activityClauses } = jiti('../src/features/team/activitySummary.ts')
const { changeLines } = jiti('../src/features/team/activity/changeLines.ts')

let seq = 0
const tool = (over = {}) => ({ callId: `c${seq++}`, name: 'mcp__vokia__backlog_set_responsible', category: 'mcp', target: '', status: 'failed', ...over })
const rows = (tools) => activityRows(tools, () => undefined, () => undefined)

test('falhas consecutivas idênticas viram uma linha com contagem', () => {
  const tools = Array.from({ length: 24 }, () => tool())
  const result = rows(tools)
  assert.equal(result.length, 1)
  assert.equal(result[0].count, 24)
  assert.equal(result[0].verb, 'Tentou definir responsável')
  assert.equal(result[0].id, tools[0].callId)
})

test('contador do resumo segue contando todas as chamadas', () => {
  assert.deepEqual(activityClauses(Array.from({ length: 24 }, () => tool())), ['usou 24 integrações'])
})

test('não agrupa status diferentes nem entradas não consecutivas', () => {
  const result = rows([tool(), tool({ status: 'ok' }), tool(), tool({ name: 'mcp__vokia__other' }), tool()])
  assert.equal(result.length, 5)
  assert.ok(result.every((row) => row.count === undefined))
})

test('linha única não ganha contagem', () => {
  assert.equal(rows([tool()])[0].count, undefined)
})

const edit = (target, over = {}) => tool({ name: 'Edit', category: 'edit', target, status: 'ok', added: 1, removed: 0, change: { added: 'novo', removed: 'antigo' }, ...over })

test('edições seguidas do mesmo arquivo viram uma linha com a soma e todos os trechos', () => {
  const result = rows([edit('src/turn.rs', { added: 5, removed: 2 }), edit('src/turn.rs', { added: 23, removed: 3 }), edit('src/turn.rs', { added: 1, removed: 8 })])
  assert.equal(result.length, 1)
  assert.equal(result[0].meta, '+29 −13')
  assert.equal(result[0].count, 3)
  assert.equal(result[0].edit.changes.length, 3)
  assert.equal(result[0].chip.label, 'turn.rs')
})

test('edições de outro arquivo, com outro status ou intercaladas não se juntam', () => {
  const result = rows([edit('a/mod.rs'), edit('b/mod.rs'), edit('b/mod.rs', { status: 'failed' }), edit('a/mod.rs')])
  assert.equal(result.length, 4)
})

test('o resumo conta arquivos editados, não chamadas', () => {
  assert.deepEqual(activityClauses([edit('a.rs'), edit('a.rs'), edit('b.rs')]), ['editou 2 arquivos'])
})

test('o diff do hover usa as linhas numeradas e cai no trecho antigo e novo sem elas', () => {
  const lines = [{ kind: 'add', text: 'x', oldLine: null, newLine: 4 }]
  assert.deepEqual(changeLines({ added: '', lines }), lines)
  assert.deepEqual(changeLines({ added: 'c\n', removed: 'a\nb' }), [
    { kind: 'del', text: 'a', oldLine: null, newLine: null },
    { kind: 'del', text: 'b', oldLine: null, newLine: null },
    { kind: 'add', text: 'c', oldLine: null, newLine: null },
  ])
})
