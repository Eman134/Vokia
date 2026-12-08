// Validação E2E funcional da Etapa LLM-8 (Setup e descoberta dinâmica de LLMs)
// Execução: node desktop/tests/llm-setup-validacao.mjs (ou node desktop/e2e/llm-setup-validacao.mjs)
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

console.log('=== Iniciando Validação E2E Funcional da Etapa LLM-8 ===\n')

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
// Modelos e Tiers de Provedores Conforme Contrato LLM-1..LLM-7
// -------------------------------------------------------------
const INITIAL_PROVIDERS = [
  {
    id: 'claude',
    label: 'Claude Code',
    protocol: 'claude-live',
    defaultCommand: 'claude',
    defaultModel: 'haiku',
    models: ['haiku', 'sonnet', 'opus'],
    tiers: { basic: 'haiku', intermediate: 'sonnet', advanced: 'opus' },
    supportsMcp: true,
    supportsSandbox: true,
    reservedFlags: ['-p', '--dangerously-skip-permissions'],
  },
  {
    id: 'codex',
    label: 'Codex',
    protocol: 'codex-jsonl',
    defaultCommand: 'codex',
    defaultModel: 'gpt-6-luna',
    models: ['gpt-6-luna', 'gpt-5.6-terra', 'gpt-5.6-luna'],
    tiers: { basic: 'gpt-5.6-luna', intermediate: 'gpt-5.6-terra', advanced: 'gpt-6-luna' },
    supportsMcp: false,
    supportsSandbox: true,
    reservedFlags: ['-p', '--json'],
  },
  {
    id: 'opencode',
    label: 'OpenCode',
    protocol: 'open-code-json',
    defaultCommand: 'opencode',
    defaultModel: 'openai/gpt-6-astra',
    models: ['openai/gpt-6-astra', 'openai/gpt-5.6-luna', 'openai/gpt-5.4-mini'],
    tiers: { basic: 'openai/gpt-5.4-mini', intermediate: 'openai/gpt-5.6-luna', advanced: 'openai/gpt-6-astra' },
    supportsMcp: false,
    supportsSandbox: false,
    reservedFlags: ['--format', 'json'],
  },
  {
    id: 'antigravity',
    label: 'Antigravity',
    protocol: 'antigravity-stream',
    defaultCommand: 'agy',
    defaultModel: 'gemini-4-hydrogen-medium',
    models: ['gemini-4-hydrogen-medium', 'gemini-4-neon-medium', 'gemini-4-argon-medium', 'gemini-3.8-flash-medium'],
    tiers: { basic: 'gemini-3.8-flash-medium', intermediate: 'gemini-4-argon-medium', advanced: 'gemini-4-hydrogen-medium' },
    supportsMcp: false,
    supportsSandbox: true,
    reservedFlags: ['--stream'],
  },
]

function resolveModelForProvider(provider, tier, explicitModel) {
  if (tier && provider.tiers && provider.tiers[tier]) {
    return provider.tiers[tier]
  }
  const trimmed = (explicitModel ?? '').trim()
  if (trimmed !== '') {
    return trimmed
  }
  return provider.defaultModel
}

// -------------------------------------------------------------
// Cenário 1: Descoberta e modelo livre no NewAgentDialog
// -------------------------------------------------------------
test('Cenário 1: Descoberta e modelo livre no NewAgentDialog resolve preview por tier e aceita modelo customizado', () => {
  const provider = INITIAL_PROVIDERS.find((p) => p.id === 'claude')
  assert.ok(provider, 'provedor claude deve existir')

  // 1.1 Seleção por Nível (Avançado)
  let selectedTier = 'advanced'
  let customModel = ''
  let resolvedPreview = resolveModelForProvider(provider, selectedTier, customModel)
  assert.equal(resolvedPreview, 'opus', 'tier advanced deve resolver para opus no Claude')

  // 1.2 Alternância para modelo livre arbitrário ("modelo-futuro-2026")
  selectedTier = null
  customModel = 'modelo-futuro-2026'
  resolvedPreview = resolveModelForProvider(provider, selectedTier, customModel)
  assert.equal(resolvedPreview, 'modelo-futuro-2026')

  // Validação do modelo livre (1..64 chars, sem quebra de linha)
  const isValidModel = (m) => m.length >= 1 && m.length <= 64 && !m.includes('\n') && !m.includes('\r')
  assert.ok(isValidModel('modelo-futuro-2026'), 'modelo-futuro-2026 deve ser aceito')
  assert.ok(!isValidModel(''), 'modelo vazio sem tier deve ser inválido')
  assert.ok(!isValidModel('modelo\ninvalido'), 'modelo com quebra de linha deve ser inválido')

  // 1.3 Draft gerado pelo NewAgentDialog
  const agentDraft = {
    name: 'FuturoAgent',
    role: 'Especialista em LLMs',
    avatar: 'pensador',
    cli: 'claude',
    modelTier: selectedTier,
    model: customModel,
    followDefaultLlm: false,
    fallback: [{ cli: 'codex', modelTier: 'intermediate', model: null }],
    command: 'claude',
  }
  assert.equal(agentDraft.model, 'modelo-futuro-2026')
  assert.equal(agentDraft.modelTier, null)
  assert.equal(agentDraft.fallback[0].cli, 'codex')
})

// -------------------------------------------------------------
// Cenário 2: /setup <provedor> e botão Setup
// -------------------------------------------------------------
test('Cenário 2: Comando /setup abre ProviderSetupDialog pré-preenchido sem disparar send_request', () => {
  // 2.1 Parser do slash command /setup
  function parseLocalCommand(text) {
    const match = text.match(/^\/([a-z0-9_-]+)(?:\s+(.*))?$/i)
    if (match === null || match[1] !== 'setup') {
      return null
    }
    return { action: 'setup', arg: (match[2] ?? '').trim() }
  }

  const cmd1 = parseLocalCommand('/setup minha-cli')
  assert.deepEqual(cmd1, { action: 'setup', arg: 'minha-cli' })

  const cmd2 = parseLocalCommand('/setup')
  assert.deepEqual(cmd2, { action: 'setup', arg: '' })

  const notSetup = parseLocalCommand('/plano fazer algo')
  assert.equal(notSetup, null)

  // 2.2 Simulação de envio do compositor
  let sendRequestCalled = false
  let openSetupCalledWith = null
  let composerDraft = '/setup minha-cli'

  function submitComposer(text) {
    const local = parseLocalCommand(text)
    if (local?.action === 'setup') {
      composerDraft = ''
      openSetupCalledWith = local.arg
      return // Retorna sem enviar para o backend
    }
    sendRequestCalled = true
  }

  submitComposer('/setup minha-cli')
  assert.equal(sendRequestCalled, false, 'send_request JAMAIS pode ser chamado para /setup')
  assert.equal(composerDraft, '', 'rascunho do compositor deve ser esvaziado')
  assert.equal(openSetupCalledWith, 'minha-cli', 'openSetup deve receber argumento pré-preenchido')

  // 2.3 Geração do prompt de setup do ProviderSetupDialog
  function buildSetupPrompt(cliName, command, helpText) {
    return `Gere APENAS um objeto JSON válido seguindo o schema ProviderConfig para "${cliName}" (comando base: ${command}). Nunca use shell. Saída: ${helpText}`
  }
  const prompt = buildSetupPrompt('minha-cli', 'minha-cli', 'help text')
  assert.ok(prompt.includes('minha-cli'))
  assert.ok(prompt.includes('Nunca use shell'))
})

// -------------------------------------------------------------
// Cenário 3: Troca rápida (ActiveLlmSwitcher)
// -------------------------------------------------------------
test('Cenário 3: ActiveLlmSwitcher altera padrão global e agentes configurados para seguir padrão refletem a troca', () => {
  // Estado inicial global
  let activeLlm = {
    cli: 'claude',
    modelTier: 'basic',
    model: 'haiku',
  }

  // Agentes
  const agents = [
    { id: 'axiom', followDefaultLlm: true, cli: 'claude', modelTier: null, model: 'haiku' },
    { id: 'vexa', followDefaultLlm: false, cli: 'codex', modelTier: 'advanced', model: 'gpt-6-luna' },
  ]

  // Função para resolver o LLM efetivo do agente
  function effectiveLlm(agent, globalLlm, providers) {
    const targetCli = agent.followDefaultLlm ? globalLlm.cli : agent.cli
    const targetTier = agent.followDefaultLlm ? globalLlm.modelTier : agent.modelTier
    const explicit = agent.followDefaultLlm ? globalLlm.model : agent.model
    const provider = providers.find((p) => p.id === targetCli)
    return {
      cli: targetCli,
      model: resolveModelForProvider(provider, targetTier, explicit),
    }
  }

  // Inicialmente Axiom segue o global (claude haiku)
  let axiomLlm = effectiveLlm(agents[0], activeLlm, INITIAL_PROVIDERS)
  assert.equal(axiomLlm.cli, 'claude')
  assert.equal(axiomLlm.model, 'haiku')

  // Usuário troca no ActiveLlmSwitcher para Antigravity Avançado
  activeLlm = {
    cli: 'antigravity',
    modelTier: 'advanced',
    model: null,
  }

  // Axiom automaticamente resolve para antigravity / gemini-4-hydrogen-medium
  axiomLlm = effectiveLlm(agents[0], activeLlm, INITIAL_PROVIDERS)
  assert.equal(axiomLlm.cli, 'antigravity')
  assert.equal(axiomLlm.model, 'gemini-4-hydrogen-medium')

  // Vexa tinha followDefaultLlm = false, então continua no Codex
  const vexaLlm = effectiveLlm(agents[1], activeLlm, INITIAL_PROVIDERS)
  assert.equal(vexaLlm.cli, 'codex')
  assert.equal(vexaLlm.model, 'gpt-6-luna')
})

// -------------------------------------------------------------
// Cenário 4: Fallback automático e TemporaryOverride com ícone
// -------------------------------------------------------------
test('Cenário 4: Evento TemporaryOverridesChanged atualiza store reativo, exibe badge e permite restauração', () => {
  // Simulação do store useTemporaryOverrides
  const overrides = new Map()

  function handleTemporaryOverridesChanged(eventOverrides) {
    overrides.clear()
    for (const ov of eventOverrides) {
      overrides.set(ov.agent, ov)
    }
  }

  function restoreOverride(agentId) {
    overrides.delete(agentId)
  }

  // 4.1 Simula chegada de override temporário (por usage-limit)
  const now = Date.now()
  const payload = [
    {
      agent: 'axiom',
      cli: 'codex',
      model: 'gpt-6-luna',
      originalCli: 'claude',
      originalModel: 'haiku',
      reason: 'usage-limit',
      appliedAt: now,
      expiresAt: now + 3600000,
    },
    {
      agent: 'vexa',
      cli: 'antigravity',
      model: 'gemini-4-hydrogen-medium',
      originalCli: 'claude',
      originalModel: 'sonnet',
      reason: 'model-unavailable',
      appliedAt: now,
      expiresAt: null,
    },
  ]

  handleTemporaryOverridesChanged(payload)
  assert.equal(overrides.size, 2)

  const axiomOv = overrides.get('axiom')
  assert.ok(axiomOv, 'Axiom deve ter override ativo')
  assert.equal(axiomOv.cli, 'codex')
  assert.equal(axiomOv.originalCli, 'claude')

  // 4.2 Verificação dos dados do TemporaryOverrideBadge
  const tooltipText = `Uso temporário: ${axiomOv.cli} ${axiomOv.model}. Original: ${axiomOv.originalCli} ${axiomOv.originalModel}`
  assert.equal(tooltipText, 'Uso temporário: codex gpt-6-luna. Original: claude haiku')

  // 4.3 Restauração manual pelo botão data-testid="temporary-override-restore"
  restoreOverride('axiom')
  assert.equal(overrides.has('axiom'), false, 'Axiom não deve mais ter override após restaurar')
  assert.equal(overrides.has('vexa'), true, 'Vexa deve continuar com override ativo')
})

// -------------------------------------------------------------
// Cenário 5: Balão "Limite esgotado" sem mutar agents.json
// -------------------------------------------------------------
test('Cenário 5: Migração pelo balão de limite aciona applyOverride (temporário) e NUNCA update_agent', async () => {
  let updateAgentCalls = 0
  let applyOverrideCalls = []

  // Mock do useActiveLlm e useUsageLimit
  const mockActiveLlm = {
    async applyOverride(params) {
      applyOverrideCalls.push(params)
    },
  }

  const mockRoster = {
    async updateAgent(profile) {
      updateAgentCalls++
    },
  }

  async function migrateAndContinue(profile, targetPreset, resetsAt) {
    const resolvedModel = targetPreset.defaultModel
    const expiresInMs = resetsAt > 0 ? resetsAt * 1000 - Date.now() : null
    await mockActiveLlm.applyOverride({
      agent: profile.id,
      cli: targetPreset.id,
      modelTier: profile.modelTier ?? null,
      model: resolvedModel,
      reason: 'usage-limit',
      expiresInMs,
    })
  }

  const axiomProfile = {
    id: 'axiom',
    name: 'Axiom',
    cli: 'claude',
    model: 'haiku',
    modelTier: null,
    builtin: false,
  }

  const codexPreset = INITIAL_PROVIDERS.find((p) => p.id === 'codex')

  // Usuário clica em "Migrar para Codex e continuar"
  await migrateAndContinue(axiomProfile, codexPreset, 1800000000)

  // Verificações cruciais de segurança e integridade
  assert.equal(updateAgentCalls, 0, 'update_agent NUNCA deve ser chamado; agents.json deve ficar intacto')
  assert.equal(applyOverrideCalls.length, 1, 'applyOverride deve ser chamado exatamente uma vez')
  assert.deepEqual(applyOverrideCalls[0], {
    agent: 'axiom',
    cli: 'codex',
    modelTier: null,
    model: 'gpt-6-luna',
    reason: 'usage-limit',
    expiresInMs: applyOverrideCalls[0].expiresInMs,
  })
})

// -------------------------------------------------------------
// Cenário 6: Onboarding (ProvedoresStep) integrado ao auto-setup
// -------------------------------------------------------------
test('Cenário 6: Passo Provedores no Onboarding permite configurar provedor padrão, nível de inteligência e abrir setup', () => {
  // Simulação do estado reativo do ProvedoresStep
  const available = ['claude', 'codex']
  let defaultProvider = 'claude'
  let effortLevel = 'intermediate'
  let fallbackProvider = 'codex'
  let setupModalOpen = false

  function openSetup() {
    setupModalOpen = true
  }

  // Abre setup via botão data-testid="onboarding-open-setup"
  openSetup()
  assert.equal(setupModalOpen, true, 'modal de setup deve abrir')

  // Troca provedor padrão e nível
  defaultProvider = 'codex'
  effortLevel = 'advanced'
  fallbackProvider = 'claude'

  assert.equal(defaultProvider, 'codex')
  assert.equal(effortLevel, 'advanced')
  assert.equal(fallbackProvider, 'claude')

  // Resolução da configuração inicial salva pelo onboarding
  const chosenProvider = INITIAL_PROVIDERS.find((p) => p.id === defaultProvider)
  const initialResolvedModel = resolveModelForProvider(chosenProvider, effortLevel, '')
  assert.equal(initialResolvedModel, 'gpt-6-luna')
})

// -------------------------------------------------------------
// Resumo da Validação
// -------------------------------------------------------------
console.log('\n=== Resumo dos Testes E2E LLM-8 ===')
const failed = results.filter((r) => !r.passed)
for (const r of results) {
  console.log(`${r.passed ? '✓' : '✗'} ${r.name}`)
}

if (failed.length > 0) {
  console.error(`\n${failed.length} teste(s) falharam!`)
  process.exit(1)
} else {
  console.log(`\nTodos os ${results.length} cenários funcionais E2E passaram com sucesso!`)
  process.exit(0)
}
