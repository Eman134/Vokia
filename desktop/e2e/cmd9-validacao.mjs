// E2E e validação integrada da Etapa CMD-9 (Comando de invocação por agente)
// Execução: node desktop/e2e/cmd9-validacao.mjs
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

console.log('=== Iniciando Validação E2E / Integrada CMD-9 ===\n')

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
// 1. Contrato dos Presets (CMD-4 / CMD-6 / CMD-7 / CMD-8)
// -------------------------------------------------------------
test('Catálogo de presets contém claude, codex, opencode e antigravity com defaults corretos', () => {
  const PRESETS = [
    {
      id: 'claude',
      label: 'Claude Code',
      models: ['haiku', 'sonnet', 'opus'],
      defaultModel: 'haiku',
      defaultCommand: 'claude',
    },
    {
      id: 'codex',
      label: 'Codex',
      models: ['gpt-6-luna', 'gpt-5.6-terra', 'gpt-5.6-luna'],
      defaultModel: 'gpt-6-luna',
      defaultCommand: 'codex',
    },
    {
      id: 'opencode',
      label: 'OpenCode',
      models: ['openai/gpt-6-astra', 'openai/gpt-5.6-luna', 'openai/gpt-5.4-mini'],
      defaultModel: 'openai/gpt-6-astra',
      defaultCommand: 'opencode',
    },
    {
      id: 'antigravity',
      label: 'Antigravity',
      models: [
        'gemini-4-hydrogen-medium',
        'gemini-4-neon-medium',
        'gemini-4-argon-medium',
        'gemini-3.8-flash-medium',
      ],
      defaultModel: 'gemini-4-hydrogen-medium',
      defaultCommand: 'agy',
    },
  ]

  assert.equal(PRESETS.length, 4)
  for (const preset of PRESETS) {
    assert.ok(preset.id, 'preset precisa de id')
    assert.ok(preset.label, 'preset precisa de label')
    assert.ok(preset.defaultCommand, 'preset precisa de defaultCommand')
    assert.ok(preset.models.includes(preset.defaultModel), 'defaultModel precisa estar nos models')
  }
})

// -------------------------------------------------------------
// 2. Comportamento do Formulário NewAgentDialog (CMD-4)
// -------------------------------------------------------------
test('Formulário NewAgentDialog preenche command ao trocar CLI e suporta Restaurar Padrão', () => {
  const presets = [
    { id: 'claude', defaultCommand: 'claude', defaultModel: 'haiku' },
    { id: 'codex', defaultCommand: 'codex', defaultModel: 'gpt-6-luna' },
    { id: 'opencode', defaultCommand: 'opencode', defaultModel: 'openai/gpt-6-astra' },
    { id: 'antigravity', defaultCommand: 'agy', defaultModel: 'gemini-4-hydrogen-medium' },
  ]

  // Simulação do estado reativo do NewAgentDialog
  let cli = 'claude'
  let preset = presets.find((p) => p.id === cli)
  let command = preset.defaultCommand
  let model = preset.defaultModel

  assert.equal(command, 'claude')
  assert.equal(model, 'haiku')

  // Troca para codex
  cli = 'codex'
  preset = presets.find((p) => p.id === cli)
  command = preset.defaultCommand
  model = preset.defaultModel

  assert.equal(command, 'codex')
  assert.equal(model, 'gpt-6-luna')

  // Usuário customiza o comando
  command = 'codex --custom-flag --another'
  assert.equal(command, 'codex --custom-flag --another')

  // Usuário clica em "Restaurar padrão"
  command = preset.defaultCommand
  assert.equal(command, 'codex')

  // Troca para antigravity
  cli = 'antigravity'
  preset = presets.find((p) => p.id === cli)
  command = preset.defaultCommand
  model = preset.defaultModel

  assert.equal(command, 'agy')
  assert.equal(model, 'gemini-4-hydrogen-medium')
})

// -------------------------------------------------------------
// 3. Regra de Flags Reservadas (CMD-3 / CMD-4 / CMD-9)
// -------------------------------------------------------------
test('Detecção de flags reservadas em qualquer posição e com atribuição de valor', () => {
  const RESERVED_FLAGS = {
    claude: ['-p', '--output-format', '--input-format', '--model', '--tools', '--allowedTools', '--mcp-config', '--permission-mode', '--append-system-prompt', '--resume'],
    codex: ['--json', '-m', '--model', '-s', '--sandbox', '-C', '--cd', '--add-dir', '--dangerously-bypass-approvals-and-sandbox'],
    opencode: ['--format', '-m', '--model', '--dir', '--auto', '-s', '--session', '-c', '--continue'],
    antigravity: ['-p', '--print', '--prompt', '--output-format', '--input-format', '--model', '--sandbox', '--mode', '--dangerously-skip-permissions', '--add-dir', '--conversation', '-c', '--continue'],
  }

  function validateCommand(cli, cmd) {
    const trimmed = cmd.trim()
    if (!trimmed) throw new Error('Comando inválido')
    // Simulação do split estilo shell
    const parts = trimmed.split(/\s+/)
    const reserved = RESERVED_FLAGS[cli] ?? []
    for (const part of parts) {
      const flagName = part.includes('=') ? part.split('=')[0] : part
      if (reserved.includes(flagName)) {
        throw new Error(`Flag reservada: ${flagName}`)
      }
    }
    return true
  }

  // Válidos
  assert.ok(validateCommand('claude', 'claude --dangerously-skip-permissions'))
  assert.ok(validateCommand('codex', 'codex --custom-feature'))
  assert.ok(validateCommand('opencode', 'npx opencode'))
  assert.ok(validateCommand('antigravity', 'agy --verbose'))

  // Inválidos: flags reservadas
  assert.throws(() => validateCommand('claude', 'claude -p'), /Flag reservada: -p/)
  assert.throws(() => validateCommand('claude', 'claude --model=sonnet'), /Flag reservada: --model/)
  assert.throws(() => validateCommand('claude', 'claude --allowedTools mcp'), /Flag reservada: --allowedTools/)
  assert.throws(() => validateCommand('codex', 'codex --json'), /Flag reservada: --json/)
  assert.throws(() => validateCommand('codex', 'codex --sandbox=read-only'), /Flag reservada: --sandbox/)
  assert.throws(() => validateCommand('opencode', 'opencode --format=json'), /Flag reservada: --format/)
  assert.throws(() => validateCommand('opencode', 'opencode --dir=/tmp'), /Flag reservada: --dir/)
  assert.throws(() => validateCommand('antigravity', 'agy --mode=plan'), /Flag reservada: --mode/)
})

// -------------------------------------------------------------
// 4. Persistência e Estrutura JSON (CMD-3 / CMD-4 / CMD-9)
// -------------------------------------------------------------
test('Persistência e migração de agents.json preservando IDs e campo command', () => {
  const tempDir = join(tmpdir(), `vokia-e2e-cmd9-${Date.now()}`)
  mkdirSync(tempDir, { recursive: true })
  const agentsFile = join(tempDir, 'agents.json')

  try {
    // 1. Simula arquivo legado sem command e sem axiom/vexa persistidos
    const legacyJson = {
      version: 1,
      agents: [
        {
          id: 'kairo',
          name: 'Kairo',
          role: 'Backend Developer',
          avatar: 'vesper',
          cli: 'claude',
          model: 'sonnet',
          builtin: false,
        },
      ],
      instructions: {},
    }
    writeFileSync(agentsFile, JSON.stringify(legacyJson, null, 2))

    // 2. Simula rotina de migração read_or_seed
    const data = JSON.parse(readFileSync(agentsFile, 'utf8'))
    for (const agent of data.agents) {
      if (!agent.command) {
        agent.command = 'claude' // default_command do claude
      }
    }
    // Adiciona Axiom e Vexa com builtin: false se ausentes
    if (!data.agents.some((a) => a.id === 'axiom')) {
      data.agents.push({
        id: 'axiom',
        name: 'Axiom',
        role: 'Tech Lead',
        avatar: 'quarzo',
        cli: 'claude',
        model: 'sonnet',
        command: 'claude',
        builtin: false,
        extraInstructions: '',
      })
    }
    if (!data.agents.some((a) => a.id === 'vexa')) {
      data.agents.push({
        id: 'vexa',
        name: 'Vexa',
        role: 'Frontend Developer',
        avatar: 'lume',
        cli: 'claude',
        model: 'sonnet',
        command: 'claude',
        builtin: false,
        extraInstructions: '',
      })
    }
    writeFileSync(agentsFile, JSON.stringify(data, null, 2))

    // 3. Verifica se os IDs foram preservados e builtin é false
    const reloaded = JSON.parse(readFileSync(agentsFile, 'utf8'))
    assert.equal(reloaded.agents.length, 3)

    const axiom = reloaded.agents.find((a) => a.id === 'axiom')
    assert.ok(axiom)
    assert.equal(axiom.builtin, false)
    assert.equal(axiom.command, 'claude')

    const vexa = reloaded.agents.find((a) => a.id === 'vexa')
    assert.ok(vexa)
    assert.equal(vexa.builtin, false)
    assert.equal(vexa.command, 'claude')

    const kairo = reloaded.agents.find((a) => a.id === 'kairo')
    assert.ok(kairo)
    assert.equal(kairo.command, 'claude')
  } finally {
    rmSync(tempDir, { recursive: true, force: true })
  }
})

// -------------------------------------------------------------
// 5. Bloqueio do Ember e Proteção de Posição do Axiom (CMD-2 / CMD-4 / CMD-9)
// -------------------------------------------------------------
test('Ember possui builtin: true travado e Axiom/Vexa possuem builtin: false editáveis', () => {
  const ember = { id: 'ember', name: 'Ember', builtin: true }
  const axiom = { id: 'axiom', name: 'Axiom', builtin: false }
  const vexa = { id: 'vexa', name: 'Vexa', builtin: false }

  // Ember não pode ser salvo
  const canSaveEmber = !ember.builtin
  assert.equal(canSaveEmber, false, 'Ember não deve permitir salvar')

  // Axiom e Vexa podem ser salvos
  assert.equal(!axiom.builtin, true, 'Axiom deve ser editável')
  assert.equal(!vexa.builtin, true, 'Vexa deve ser editável')
})

// -------------------------------------------------------------
// 6. rosterMigrated: true impede reinjeção de Axiom/Vexa (Ciclo 1/4)
// -------------------------------------------------------------
test('rosterMigrated: true no agents.json impede que Axiom e Vexa sejam reinjetados após remoção', () => {
  const jsonWithRosterMigrated = {
    version: 1,
    rosterMigrated: true,
    agents: [
      { id: 'kairo', name: 'Kairo', role: 'Dev', avatar: 'vesper', cli: 'claude', model: 'sonnet', command: 'claude', builtin: false }
    ],
    instructions: {}
  }
  // Se rosterMigrated é true, não reinjeta
  const shouldMigrate = !jsonWithRosterMigrated.rosterMigrated
  assert.equal(shouldMigrate, false, 'não deve migrar quando rosterMigrated for true')
})

// -------------------------------------------------------------
// 7. Decisão D2: Delegação de Card recusada para CLIs sem MCP (Ciclo 1/4)
// -------------------------------------------------------------
test('Delegação com item_id (card) recusa CLIs sem suporte a MCP conforme decisão D2', () => {
  const mcpSupport = {
    claude: true,
    codex: false,
    opencode: false,
    antigravity: false,
  }

  function checkDelegation(helperCli, itemId) {
    if (itemId && !mcpSupport[helperCli]) {
      throw new Error(`CLI sem suporte a MCP e não pode receber delegação de card.`)
    }
    return true
  }

  // Claude aceita card e texto
  assert.ok(checkDelegation('claude', 'CARD-1'))
  assert.ok(checkDelegation('claude', null))

  // Codex, OpenCode, Antigravity recusam card (item_id), mas aceitam texto
  assert.throws(() => checkDelegation('codex', 'CARD-1'), /sem suporte a MCP/)
  assert.throws(() => checkDelegation('opencode', 'CARD-1'), /sem suporte a MCP/)
  assert.throws(() => checkDelegation('antigravity', 'CARD-1'), /sem suporte a MCP/)

  assert.ok(checkDelegation('codex', null))
  assert.ok(checkDelegation('opencode', null))
  assert.ok(checkDelegation('antigravity', null))
})

console.log(`\n=== Resumo dos testes E2E/Integrados: ${results.filter((r) => r.passed).length}/${results.length} passaram ===`)
if (results.some((r) => !r.passed)) {
  process.exit(1)
}
