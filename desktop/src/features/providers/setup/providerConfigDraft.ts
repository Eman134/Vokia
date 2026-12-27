import { i18n } from '../../../i18n'
import type { ModelTier } from '../../team/teamApi'
import type { GenericCliSpec, ProviderConfig, ProviderWithStatus, TestProviderResult, ToolTransport } from '../providersApi'

const t = (key: string, params: Record<string, unknown> = {}) => i18n.global.t(key, params)
const MCP_NATIVE_PROTOCOLS: readonly ProviderConfig['protocol'][] = ['claude-live', 'codex-app-server', 'codex-jsonl', 'acp']
export const MODEL_TIERS: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']

export function createEmptyConfig(): ProviderConfig {
  return {
    id: '',
    label: '',
    protocol: 'generic-cli',
    defaultCommand: '',
    defaultModel: '',
    models: [],
    tiers: { basic: '', intermediate: '', advanced: '' },
    supportsMcp: false,
    toolTransport: 'vokia-cli',
    supportsSandbox: false,
    reservedFlags: [],
    rateLimitPatterns: [],
    modelUnavailablePatterns: [],
    discovery: null,
    generic: null,
    builtinSeed: false,
  }
}

// Cópia profunda: o rascunho da edição não pode mexer no provedor da lista antes de salvar.
export function cloneConfig(provider: ProviderWithStatus): ProviderConfig {
  return {
    ...provider,
    models: [...provider.models],
    tiers: { ...provider.tiers },
    tierEfforts: { ...provider.tierEfforts },
    reservedFlags: [...provider.reservedFlags],
    rateLimitPatterns: [...provider.rateLimitPatterns],
    modelUnavailablePatterns: [...provider.modelUnavailablePatterns],
    discovery: provider.discovery ? { ...provider.discovery, args: [...provider.discovery.args] } : null,
    generic: provider.generic
      ? {
          ...provider.generic,
          promptArgs: [...provider.generic.promptArgs],
          jsonOutputArgs: [...provider.generic.jsonOutputArgs],
          textJsonPaths: [...provider.generic.textJsonPaths],
          errorJsonPaths: [...provider.generic.errorJsonPaths],
          sandboxArgs: { ...provider.generic.sandboxArgs },
        }
      : null,
  }
}

// Espelha ISOLATED_SANDBOX_KEY de src-tauri/src/orchestrator/adapters/isolation.rs.
const ISOLATED_SANDBOX_KEY = 'isolated'
// O mesmo que o backend assume quando a CLI personalizada não descreve o formato.
const EMPTY_GENERIC_SPEC: GenericCliSpec = {
  promptArgs: [],
  promptViaStdin: false,
  jsonOutputArgs: [],
  textJsonPaths: [],
  errorJsonPaths: [],
  sandboxArgs: {},
}
const ARGUMENT_PATTERN = /"([^"]*)"|\S+/g

export function isolatedArgsText(config: ProviderConfig): string {
  const args = config.generic?.sandboxArgs?.[ISOLATED_SANDBOX_KEY] ?? []
  return args.map((arg) => (arg === '' || /\s/.test(arg) ? `"${arg}"` : arg)).join(' ')
}

export function setIsolatedArgs(config: ProviderConfig, text: string): void {
  const args = [...text.matchAll(ARGUMENT_PATTERN)].map((match) => match[1] ?? match[0])
  if (!config.generic && args.length === 0) return
  const generic = config.generic ?? EMPTY_GENERIC_SPEC
  config.generic = { ...generic, sandboxArgs: { ...generic.sandboxArgs, [ISOLATED_SANDBOX_KEY]: args } }
}

export function mergeIntoEmpty(config: Partial<ProviderConfig>): ProviderConfig {
  const empty = createEmptyConfig()
  return { ...empty, ...config, tiers: { ...empty.tiers, ...config.tiers } }
}

export function effectiveTransport(provider: ProviderConfig): ToolTransport {
  if (provider.toolTransport === 'none') return 'none'
  return MCP_NATIVE_PROTOCOLS.includes(provider.protocol) ? 'mcp-native' : 'vokia-cli'
}

export function transportLabel(transport: ToolTransport): string {
  const keys: Record<ToolTransport, string> = {
    'mcp-native': 'providers.setup.transportMcp',
    'vokia-cli': 'providers.setup.transportVokiaCli',
    none: 'providers.setup.transportNone',
  }
  return t(keys[transport])
}

// O teste usa o modelo intermediário, que é o que a maioria dos agentes roda.
export function testModelOf(config: ProviderConfig): string | undefined {
  return config.tiers.intermediate || config.defaultModel || config.models[0] || undefined
}

export function testErrorText(result: TestProviderResult): string {
  if (result.errorKind === 'model-unavailable') return t('providers.setup.errorModelUnavailable', { detail: result.errorMessage ?? t('providers.setup.noDetails') })
  if (result.errorKind === 'limit') return t('providers.setup.errorLimit', { detail: result.errorMessage ?? t('providers.setup.tryAnotherProvider') })
  return result.errorMessage ?? t('providers.setup.errorTestFailed')
}

export function changedTiers(draft: ProviderConfig, original: ProviderConfig['tiers']): ModelTier[] {
  return MODEL_TIERS.filter((tier) => (draft.tiers[tier] ?? '').trim() !== (original[tier] ?? '').trim())
}
