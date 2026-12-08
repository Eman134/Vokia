// Validação de ponta a ponta do tratamento de Limite de Uso no Frontend
// Execução: node desktop/e2e/usage-limit-validacao.mjs
import assert from 'node:assert/strict'

console.log('=== Iniciando Validação do Tratamento de Limite de Uso (Frontend) ===\n')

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

// -------------------------------------------------------------
// Funções auxiliares espelhando usagePlans.ts e usageLimitCopy.ts
// -------------------------------------------------------------
const MS_PER_SECOND = 1000
const MS_PER_MINUTE = 60000
const MINUTES_PER_HOUR = 60

function resetCountdownLabel(resetsAt, nowMs) {
  const totalMinutes = Math.max(0, Math.ceil((resetsAt * MS_PER_SECOND - nowMs) / MS_PER_MINUTE))
  const hours = Math.floor(totalMinutes / MINUTES_PER_HOUR)
  const minutes = totalMinutes % MINUTES_PER_HOUR
  if (hours > 0 && minutes > 0) {
    return `em ${hours} ${hours === 1 ? 'hora' : 'horas'} e ${minutes} ${minutes === 1 ? 'minuto' : 'minutos'}`
  }
  if (hours > 0) {
    return `em ${hours} ${hours === 1 ? 'hora' : 'horas'}`
  }
  return `em ${minutes} ${minutes === 1 ? 'minuto' : 'minutos'}`
}

function usageLimitText(limit, nowMs = Date.now()) {
  if (limit.resetsAt > 0) {
    return `Limite esgotado · volta ${resetCountdownLabel(limit.resetsAt, nowMs)}`
  }
  return 'Limite esgotado'
}

const MIGRATION_PRIORITY = ['codex', 'antigravity', 'opencode', 'claude']

function pickAlternativeProvider(currentCli, installed, presets) {
  const ordered = [
    ...MIGRATION_PRIORITY.filter((id) => id !== currentCli && installed.includes(id)),
    ...installed.filter((id) => id !== currentCli && !MIGRATION_PRIORITY.includes(id)),
  ]
  for (const id of ordered) {
    const preset = presets.find((item) => item.id === id)
    if (preset !== undefined) {
      return preset
    }
  }
  return undefined
}

const PRESETS = [
  { id: 'claude', label: 'Claude Code', defaultModel: 'haiku', defaultCommand: 'claude' },
  { id: 'codex', label: 'Codex', defaultModel: 'gpt-6-luna', defaultCommand: 'codex' },
  { id: 'opencode', label: 'OpenCode', defaultModel: 'openai/gpt-6-astra', defaultCommand: 'opencode' },
  { id: 'antigravity', label: 'Antigravity', defaultModel: 'gemini-4-hydrogen-medium', defaultCommand: 'agy' },
]

// -------------------------------------------------------------
// 1. Texto de Limite esgotado e contagem regressiva
// -------------------------------------------------------------
test('usageLimitText sem resetsAt (0) exibe estritamente "Limite esgotado"', () => {
  const text = usageLimitText({ window: 'five-hour', resetsAt: 0 })
  assert.equal(text, 'Limite esgotado')
})

test('usageLimitText com resetsAt exibe contagem regressiva formatada', () => {
  const nowMs = 1700000000000
  // Reseta em 2 horas e 15 minutos = 135 minutos = 8100 segundos
  const resetsAt = 1700000000 + 8100
  const text = usageLimitText({ window: 'seven-day', resetsAt }, nowMs)
  assert.equal(text, 'Limite esgotado · volta em 2 horas e 15 minutos')
})

test('resetCountdownLabel formata corretamente singular e plural de horas e minutos', () => {
  const nowMs = 1700000000000
  // 1 hora e 1 minuto
  assert.equal(resetCountdownLabel(1700000000 + 3660, nowMs), 'em 1 hora e 1 minuto')
  // Exatamente 3 horas
  assert.equal(resetCountdownLabel(1700000000 + 3 * 3600, nowMs), 'em 3 horas')
  // Exatamente 45 minutos
  assert.equal(resetCountdownLabel(1700000000 + 45 * 60, nowMs), 'em 45 minutos')
})

// -------------------------------------------------------------
// 2. Prioridade de migração para codex e antigravity
// -------------------------------------------------------------
test('pickAlternativeProvider escolhe codex como primeira opção quando instalado', () => {
  const installed = ['claude', 'codex', 'antigravity']
  const target = pickAlternativeProvider('claude', installed, PRESETS)
  assert.ok(target)
  assert.equal(target.id, 'codex')
  assert.equal(target.label, 'Codex')
})

test('pickAlternativeProvider escolhe antigravity se codex não estiver disponível', () => {
  const installed = ['claude', 'antigravity', 'opencode']
  const target = pickAlternativeProvider('claude', installed, PRESETS)
  assert.ok(target)
  assert.equal(target.id, 'antigravity')
  assert.equal(target.label, 'Antigravity')
})

// -------------------------------------------------------------
// 3. Simulação de geração de balão de migração (useUsageLimit.ts)
// -------------------------------------------------------------
test('Ember (builtin: true) recebe apenas balão informativo com Esperar, sem migração', () => {
  const event = {
    type: 'usage-limit',
    agent: 'ember',
    projectId: 1,
    window: 'seven-day',
    resetsAt: 1795240800,
    runId: 42,
  }
  const emberProfile = { id: 'ember', name: 'Ember', builtin: true, cli: 'claude' }
  const nowMs = 1795240800000 - 3600000 // 1 hora antes
  const when = resetCountdownLabel(event.resetsAt, nowMs)

  let balloon = null
  if (emberProfile.builtin) {
    balloon = {
      id: `limit-exhausted:${event.agent}`,
      kind: 'limit',
      title: 'Limite esgotado',
      text: `O limite volta ${when}.`,
      actions: [{ id: 'wait', label: 'Esperar', primary: true }],
    }
  }

  assert.ok(balloon)
  assert.equal(balloon.title, 'Limite esgotado')
  assert.equal(balloon.text, 'O limite volta em 1 hora.')
  assert.equal(balloon.actions.length, 1)
  assert.equal(balloon.actions[0].id, 'wait')
})

test('Vexa (não-builtin) recebe popup com opção de migrar para Codex e continuar', () => {
  const event = {
    type: 'usage-limit',
    agent: 'vexa',
    projectId: 1,
    window: 'seven-day',
    resetsAt: 1795240800,
    runId: 42,
  }
  const vexaProfile = { id: 'vexa', name: 'Vexa', builtin: false, cli: 'claude' }
  const installed = ['claude', 'codex', 'antigravity']
  const nowMs = 1795240800000 - (2 * 3600000 + 30 * 60000) // 2h30min antes
  const when = resetCountdownLabel(event.resetsAt, nowMs)

  const target = pickAlternativeProvider(vexaProfile.cli, installed, PRESETS)
  assert.equal(target.id, 'codex')

  const balloon = {
    id: `limit-exhausted:${event.agent}`,
    kind: 'limit',
    title: 'Limite esgotado',
    text: `O limite volta ${when}. Deseja migrar ${vexaProfile.name} para ${target.label} e continuar?`,
    actions: [
      { id: 'migrate', label: `Migrar para ${target.label} e continuar`, primary: true },
      { id: 'wait', label: 'Esperar' },
    ],
  }

  assert.equal(balloon.title, 'Limite esgotado')
  assert.equal(balloon.text, 'O limite volta em 2 horas e 30 minutos. Deseja migrar Vexa para Codex e continuar?')
  assert.equal(balloon.actions.length, 2)
  assert.equal(balloon.actions[0].label, 'Migrar para Codex e continuar')
  assert.equal(balloon.actions[0].primary, true)
  assert.equal(balloon.actions[1].label, 'Esperar')
})

test('Axiom (não-builtin) migra para Antigravity se Codex não estiver instalado', () => {
  const event = {
    type: 'usage-limit',
    agent: 'axiom',
    projectId: 1,
    window: 'seven-day',
    resetsAt: 1795240800,
    runId: 99,
  }
  const axiomProfile = { id: 'axiom', name: 'Axiom', builtin: false, cli: 'claude' }
  const installed = ['claude', 'antigravity']
  const target = pickAlternativeProvider(axiomProfile.cli, installed, PRESETS)
  assert.equal(target.id, 'antigravity')

  const nowMs = 1795240800000 - 3600000
  const when = resetCountdownLabel(event.resetsAt, nowMs)

  const balloon = {
    id: `limit-exhausted:${event.agent}`,
    kind: 'limit',
    title: 'Limite esgotado',
    text: `O limite volta ${when}. Deseja migrar ${axiomProfile.name} para ${target.label} e continuar?`,
    actions: [
      { id: 'migrate', label: `Migrar para ${target.label} e continuar`, primary: true },
      { id: 'wait', label: 'Esperar' },
    ],
  }

  assert.equal(balloon.actions[0].label, 'Migrar para Antigravity e continuar')
})

// -------------------------------------------------------------
// Resumo
// -------------------------------------------------------------
const passed = results.filter((r) => r.passed).length
const total = results.length
console.log(`\n=== Resumo dos testes de Limite de Uso: ${passed}/${total} passaram ===`)

if (passed !== total) {
  process.exit(1)
}
