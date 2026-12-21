// Validação: exibição explícita de mcp__vokia__shell e argumentos de tools Vokia na timeline
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/mcp-vokia-shell-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { mcpToolRow } = jiti('../src/features/team/activity/mcpToolRows.ts')
const { activeToolSummary } = jiti('../src/features/team/activity/toolRows.ts')

function makeTool(overrides = {}) {
  return {
    callId: 'call-1',
    name: 'mcp__vokia__shell',
    category: 'mcp',
    target: '',
    status: 'running',
    ...overrides,
  }
}

test('mcp__vokia__shell com target exibe ícone de comando e a linha do comando', () => {
  const row = mcpToolRow(makeTool({ target: 'cargo test --quiet -- --skip live_session' }), false)
  assert.ok(row)
  assert.equal(row.icon, 'command')
  assert.equal(row.chip, undefined)
  assert.equal(row.command, 'cargo test --quiet -- --skip live_session')
  assert.equal(row.failed, false)
})

test('mcp__vokia__shell sem target extrai o primeiro comando e contagem do args', () => {
  const row = mcpToolRow(
    makeTool({
      status: 'failed',
      args: 'commands=["cargo check --bins", "git status"] timeoutMs=60000',
    }),
    true,
  )
  assert.ok(row)
  assert.equal(row.icon, 'command')
  assert.equal(row.failed, true)
  assert.equal(row.command, 'cargo check --bins (+1)')
})

test('activeToolSummary inclui o comando quando não há chip nem text', () => {
  const summary = activeToolSummary(
    { tools: [makeTool({ target: 'npm run typecheck' })] },
    () => undefined,
    () => undefined,
  )
  assert.ok(summary)
  assert.equal(summary.icon, 'command')
  assert.ok(summary.label.includes('npm run typecheck'), `esperava o comando no resumo, veio: ${summary.label}`)
})

test('outra tool Vokia sem spec preserva args no tooltip do chip', () => {
  const row = mcpToolRow(
    makeTool({ name: 'mcp__vokia__custom_tool', args: 'foo=bar baz=1' }),
    false,
  )
  assert.ok(row)
  assert.equal(row.chip?.label, 'custom_tool')
  assert.equal(row.chip?.title, 'mcp__vokia__custom_tool · foo=bar baz=1')
})
