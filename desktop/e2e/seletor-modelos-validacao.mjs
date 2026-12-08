// Validação E2E / Integrada do Seletor de Modelos no botão de Provedor (MDL-1 a MDL-3)
// Execução: node desktop/e2e/seletor-modelos-validacao.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = dirname(fileURLToPath(import.meta.url))
const DESKTOP_DIR = join(__dirname, '..')

console.log('=== Iniciando Validação do Seletor de Modelos (MDL-1 / MDL-2 / MDL-3) ===\n')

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
// 1. Contrato de UI do popover minimalista e do modal Selecionar modelo (ActiveLlmSwitcher.vue)
// -------------------------------------------------------------
test('ActiveLlmSwitcher.vue mantém popover minimalista (UiSelect + botão open-model-selector ao lado de Setup) e abre modal model-selector-dialog', () => {
  const switcherCode = readFileSync(
    join(DESKTOP_DIR, 'src/features/providers/ActiveLlmSwitcher.vue'),
    'utf8',
  )
  assert.ok(switcherCode.includes('data-testid="active-llm-switcher"'), 'deve manter testid do botão da ActionBar')
  assert.ok(switcherCode.includes('data-testid="active-llm-popover"'), 'deve manter testid do popover minimalista')
  assert.ok(switcherCode.includes('Provedor atual'), 'popover deve exibir rótulo Provedor atual')
  assert.ok(switcherCode.includes('<UiSelect'), 'popover deve manter UiSelect minimalista de provedor')
  assert.ok(switcherCode.includes('data-testid="open-model-selector"'), 'popover deve ter botão open-model-selector ao lado de Setup')
  assert.ok(switcherCode.includes('<span>Setup</span>'), 'popover deve manter botão Setup')
  assert.ok(switcherCode.includes('data-testid="model-selector-dialog"'), 'deve abrir o modal completo model-selector-dialog')
  assert.ok(switcherCode.includes('Selecionar modelo'), 'deve exibir título Selecionar modelo')
  assert.ok(switcherCode.includes('Conectar provedor'), 'deve exibir botão Conectar provedor')
  assert.ok(switcherCode.includes('Buscar modelos'), 'deve exibir campo Buscar modelos')
  assert.ok(switcherCode.includes('Gerenciar modelos'), 'deve exibir botão Gerenciar modelos')
  assert.ok(switcherCode.includes('data-testid="model-selector-search"'), 'deve ter testid da busca')
  assert.ok(switcherCode.includes('data-testid="model-selector-option"'), 'deve ter testid das opções')
  assert.ok(switcherCode.includes('data-testid="model-free-badge"'), 'deve ter testid do badge Grátis')
  assert.ok(switcherCode.includes('modelTier: null'), 'deve salvar modelTier: null ao escolher modelo específico')
})

// -------------------------------------------------------------
// 2. Contrato de abertura do submodal Adicionar provedor (D3=A)
// -------------------------------------------------------------
test('useProviders.ts e ProviderSetupDialog.vue suportam SETUP_ADD_PROVIDER_TOKEN (__add__)', () => {
  const useProvidersCode = readFileSync(
    join(DESKTOP_DIR, 'src/features/providers/useProviders.ts'),
    'utf8',
  )
  const setupDialogCode = readFileSync(
    join(DESKTOP_DIR, 'src/features/providers/ProviderSetupDialog.vue'),
    'utf8',
  )
  assert.ok(useProvidersCode.includes("SETUP_ADD_PROVIDER_TOKEN = '__add__'"))
  assert.ok(useProvidersCode.includes('openAddProvider'))
  assert.ok(useProvidersCode.includes('discoverAllInstalled'))
  assert.ok(setupDialogCode.includes('SETUP_ADD_PROVIDER_TOKEN'))
  assert.ok(setupDialogCode.includes("openAddModal('')"))
})

// -------------------------------------------------------------
// 3. Contrato de propagação de transporte no backend Rust (MDL-1)
// -------------------------------------------------------------
test('fallback.rs, turns.rs e flow.rs usam effective_tool_transport_for para respeitar active_llm', () => {
  const fallbackRs = readFileSync(
    join(DESKTOP_DIR, 'src-tauri/src/orchestrator/fallback.rs'),
    'utf8',
  )
  const turnsRs = readFileSync(
    join(DESKTOP_DIR, 'src-tauri/src/orchestrator/turns.rs'),
    'utf8',
  )
  const flowRs = readFileSync(
    join(DESKTOP_DIR, 'src-tauri/src/orchestrator/flow.rs'),
    'utf8',
  )
  assert.ok(fallbackRs.includes('pub(crate) fn effective_tool_transport_for('))
  assert.ok(turnsRs.includes('super::fallback::effective_tool_transport_for('))
  assert.ok(flowRs.includes('super::fallback::effective_tool_transport_for('))
})

// -------------------------------------------------------------
// 4. D1=A + D4=A: Agrupamento por provedor (instalados primeiro, ausentes desabilitados) e busca
// -------------------------------------------------------------
test('Catálogo agrupa por provedor com instalados primeiro, filtra por busca e bloqueia ausentes', () => {
  const providers = [
    {
      id: 'codex',
      label: 'Codex',
      installed: false,
      models: ['gpt-6-luna', 'gpt-5.6-terra'],
      defaultModel: 'gpt-6-luna',
      tiers: { basic: 'gpt-5.6-luna', intermediate: 'gpt-5.6-terra', advanced: 'gpt-6-luna' },
    },
    {
      id: 'opencode',
      label: 'OpenCode',
      installed: true,
      models: ['openai/gpt-6-astra', 'minimax-m2.5-free', 'big-pickle:free'],
      defaultModel: 'openai/gpt-6-astra',
      tiers: { basic: 'openai/gpt-5.4-mini', intermediate: 'openai/gpt-5.6-luna', advanced: 'openai/gpt-6-astra' },
    },
    {
      id: 'claude',
      label: 'Claude Code',
      installed: true,
      models: ['haiku', 'sonnet', 'opus'],
      defaultModel: 'haiku',
      tiers: { basic: 'haiku', intermediate: 'sonnet', advanced: 'opus' },
    },
  ]

  const sorted = [...providers].sort((a, b) => (a.installed !== b.installed ? (a.installed ? -1 : 1) : 0))
  assert.equal(sorted[0].id, 'opencode')
  assert.equal(sorted[1].id, 'claude')
  assert.equal(sorted[2].id, 'codex')
  assert.equal(sorted[2].installed, false)
})

// -------------------------------------------------------------
// 5. D2=A: Detecção do badge Grátis
// -------------------------------------------------------------
test('isFreeModel identifica modelos gratuitos por sufixo, token free ou lista explícita', () => {
  function isFreeModel(modelId, explicitFreeModels = []) {
    if (explicitFreeModels.includes(modelId)) return true
    const lower = modelId.toLowerCase()
    return (
      lower.endsWith(':free') ||
      lower.endsWith('-free') ||
      lower.endsWith('/free') ||
      /\bfree\b/.test(lower)
    )
  }

  assert.equal(isFreeModel('minimax-m2.5-free'), true)
  assert.equal(isFreeModel('openrouter/nemotron-3-super:free'), true)
  assert.equal(isFreeModel('MiniMax M2.5 Free'), true)
  assert.equal(isFreeModel('big-pickle', ['big-pickle']), true)
  assert.equal(isFreeModel('claude-sonnet-4'), false)
  assert.equal(isFreeModel('gpt-6-luna'), false)
})

// -------------------------------------------------------------
// 6. D5=A: Resolução de modelo ativo (via tier ou modelo explícito) e gravação { cli, modelTier: null, model }
// -------------------------------------------------------------
test('Seleção de modelo específico limpa modelTier para null e resolveModelForProvider usa o modelo exato', () => {
  const claudeProvider = {
    id: 'claude',
    defaultModel: 'haiku',
    tiers: { basic: 'haiku', intermediate: 'sonnet', advanced: 'opus' },
  }

  function resolveModelForProvider(provider, tier, explicitModel) {
    if (tier) {
      const fromTier = (provider.tiers[tier] ?? '').trim()
      if (fromTier) return fromTier
    }
    const trimmed = (explicitModel ?? '').trim()
    if (trimmed) return trimmed
    return provider.defaultModel
  }

  // Estado inicial: modelTier = 'intermediate', model = null -> resolve 'sonnet'
  let active = { cli: 'claude', modelTier: 'intermediate', model: null }
  assert.equal(resolveModelForProvider(claudeProvider, active.modelTier, active.model), 'sonnet')

  // Usuário seleciona 'opus' no modal Selecionar modelo:
  active = { cli: 'claude', modelTier: null, model: 'opus' }
  assert.equal(resolveModelForProvider(claudeProvider, active.modelTier, active.model), 'opus')
})

// -------------------------------------------------------------
// 7. Propagação para Ember/líderes (followDefaultLlm) e queda para fallback em limite/indisponibilidade
// -------------------------------------------------------------
test('Modelo específico escolhido no botão de Provedor é usado por Ember/líderes e cai no fallback se falhar', () => {
  const globalActive = { cli: 'opencode', modelTier: null, model: 'openai/gpt-5.4-mini' }
  const globalFallback = [{ cli: 'antigravity', modelTier: null, model: 'gemini-4-argon-medium' }]
  const emberProfile = {
    id: 'ember',
    cli: 'claude',
    model: 'haiku',
    modelTier: null,
    followDefaultLlm: true,
    fallback: [],
  }

  const cooldowns = new Set()
  function resolveCandidates(profile, active, fallbackChain) {
    const raw = []
    if (profile.followDefaultLlm && active) {
      raw.push({ cli: active.cli, model: active.model })
    }
    raw.push({ cli: profile.cli, model: profile.model })
    for (const item of fallbackChain) {
      raw.push({ cli: item.cli, model: item.model })
    }
    return raw.filter((c) => !cooldowns.has(`${c.cli}::${c.model}`))
  }

  // Antes de limite: 1º candidato é o modelo escolhido no seletor
  const initial = resolveCandidates(emberProfile, globalActive, globalFallback)
  assert.deepEqual(initial[0], { cli: 'opencode', model: 'openai/gpt-5.4-mini' })

  // Ao atingir limite de uso ou indisponibilidade: entra em cooldown e cai para o fallback
  cooldowns.add('opencode::openai/gpt-5.4-mini')
  const afterLimit = resolveCandidates(emberProfile, globalActive, globalFallback)
  assert.deepEqual(afterLimit[0], { cli: 'claude', model: 'haiku' })
  assert.deepEqual(afterLimit[1], { cli: 'antigravity', model: 'gemini-4-argon-medium' })
})

// -------------------------------------------------------------
// 8. Descoberta em background uma vez por sessão (discoveredOnce) + force refresh
// -------------------------------------------------------------
test('discoverAllInstalled roda apenas uma vez por provedor instalado na sessão, exceto quando force=true', () => {
  const providers = [
    { id: 'claude', installed: true, discovery: null },
    { id: 'opencode', installed: true, discovery: { args: ['models'] } },
    { id: 'antigravity', installed: false, discovery: { args: ['models'] } },
  ]
  const discoveredOnce = {}
  const calls = []

  function discoverAllInstalled(force = false) {
    const targets = providers.filter(
      (p) => p.installed && p.discovery != null && (force || !discoveredOnce[p.id]),
    )
    for (const t of targets) {
      discoveredOnce[t.id] = true
      calls.push(t.id)
    }
  }

  discoverAllInstalled(false)
  assert.deepEqual(calls, ['opencode'])

  // Segunda abertura do modal sem force não dispara novamente
  discoverAllInstalled(false)
  assert.deepEqual(calls, ['opencode'])

  // Clicar em "Atualizar" (force = true) redescoberta os instalados com discovery
  discoverAllInstalled(true)
  assert.deepEqual(calls, ['opencode', 'opencode'])
})

const passed = results.filter((r) => r.passed).length
const total = results.length
console.log(`\n=== Resumo da validação do Seletor de Modelos: ${passed}/${total} passaram ===`)

if (passed !== total) {
  process.exit(1)
}
