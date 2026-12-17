import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { pickMigrationTargets } = jiti('../src/features/usage/migrationTarget.ts')

const preset = (id, overrides = {}) => ({
  id,
  label: id.toUpperCase(),
  models: [],
  defaultModel: `${id}-default`,
  tiers: { basic: `${id}-basic`, intermediate: `${id}-mid`, advanced: `${id}-adv` },
  ...overrides,
})
const PRESETS = [preset('claude'), preset('codex'), preset('gemini'), preset('opencode', { enabled: false })]
const ALL_INSTALLED = ['claude', 'codex', 'gemini', 'opencode']

const pickAll = (overrides) =>
  pickMigrationTargets({
    currentCli: 'claude',
    installed: ALL_INSTALLED,
    presets: PRESETS,
    profileFallback: [],
    globalChain: [],
    agentTier: null,
    needsTools: false,
    ...overrides,
  })
const pick = (overrides) => pickAll(overrides)[0]

test('sem reserva configurada oferece os outros provedores instalados e ativos', () => {
  assert.deepEqual(pickAll({}).map((target) => target.preset.id), ['codex', 'gemini'])
})

test('a reserva configurada vem antes e não repete nas demais opções', () => {
  assert.deepEqual(pickAll({ globalChain: [{ cli: 'gemini' }] }).map((target) => target.preset.id), ['gemini', 'codex'])
})

test('sem nenhum outro provedor utilizável não há opção', () => {
  assert.deepEqual(pickAll({ installed: ['claude'] }), [])
})

test('agente que exige ferramentas só recebe provedores com ferramentas', () => {
  const presets = [preset('claude'), preset('codex', { toolTransport: 'none' }), preset('gemini', { toolTransport: 'mcp-native' })]
  assert.deepEqual(pickAll({ presets, needsTools: true }).map((target) => target.preset.id), ['gemini'])
})

test('a reserva do agente vem antes da global', () => {
  const target = pick({ profileFallback: [{ cli: 'gemini' }], globalChain: [{ cli: 'codex' }] })
  assert.equal(target.preset.id, 'gemini')
})

test('sem reserva do agente usa a cadeia global', () => {
  assert.equal(pick({ globalChain: [{ cli: 'codex' }] }).preset.id, 'codex')
})

test('pula o provedor atual, os não instalados e os desativados', () => {
  const target = pick({
    profileFallback: [{ cli: 'claude' }, { cli: 'opencode' }, { cli: 'gemini' }, { cli: 'codex' }],
    installed: ['claude', 'opencode', 'codex'],
  })
  assert.equal(target.preset.id, 'codex')
  assert.equal(pick({ profileFallback: [{ cli: 'claude' }, { cli: 'opencode' }], installed: ['claude', 'opencode'] }), undefined)
})

test('respeita o modelo escolhido na reserva', () => {
  assert.deepEqual(pick({ profileFallback: [{ cli: 'gemini', model: 'gemini-2.5-pro' }] }), {
    preset: PRESETS[2],
    model: 'gemini-2.5-pro',
    modelTier: null,
  })
  const byTier = pick({ profileFallback: [{ cli: 'gemini', modelTier: 'advanced' }], agentTier: 'basic' })
  assert.equal(byTier.model, 'gemini-adv')
  assert.equal(byTier.modelTier, 'advanced')
})

test('reserva sem modelo usa o nível do agente e, sem ele, o padrão do provedor', () => {
  assert.equal(pick({ profileFallback: [{ cli: 'codex' }], agentTier: 'intermediate' }).model, 'codex-mid')
  assert.equal(pick({ profileFallback: [{ cli: 'codex' }] }).model, 'codex-default')
})
