import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { useRoster } from '../team/useRoster'
import {
  autoConfigureProvider,
  buildSetupPrompt,
  cancelProviderLogin,
  checkProviderStatus,
  deleteProvider,
  deleteProviderEnv,
  discoverProviderModels,
  getProviderLoginState,
  inspectCli,
  listProviderEnv,
  listProviders,
  logoutProvider,
  saveProvider,
  setProviderEnabled,
  setProviderEnv,
  startProviderLogin,
  submitProviderLoginCode,
  testProviderConfig,
  type DiscoverModelsResult,
  type InspectCliResult,
  type ProviderConfig,
  type ProviderEnvVarView,
  type ProviderLoginState,
  type ProviderLogoutResult,
  type ProviderStatusSummary,
  type ProviderWithStatus,
  type TestProviderResult,
} from './providersApi'

export const SETUP_ADD_PROVIDER_TOKEN = '__add__'

export const useProviders = defineStore('providers', () => {
  const providers = ref<ProviderWithStatus[]>([])
  const loading = ref(false)
  const discovering = ref<Record<string, boolean>>({})
  const checkingStatus = ref<Record<string, boolean>>({})
  const error = ref<string | null>(null)

  const discoveredOnce = ref<Record<string, boolean>>({})
  const setupOpen = ref(false)
  const setupInitialProvider = ref('')

  function openSetup(provider?: string): void {
    setupInitialProvider.value = provider?.trim() ?? ''
    setupOpen.value = true
  }

  function openAddProvider(): void {
    openSetup(SETUP_ADD_PROVIDER_TOKEN)
  }

  function closeSetup(): void {
    setupOpen.value = false
    setupInitialProvider.value = ''
  }

  async function load(): Promise<void> {
    loading.value = true
    error.value = null
    try {
      providers.value = await listProviders()
    } catch (err) {
      error.value = String(err)
      throw err
    } finally {
      loading.value = false
    }
  }

  async function checkStatus(id?: string): Promise<ProviderStatusSummary[]> {
    const targetIds = id ? [id] : providers.value.map((p) => p.id)
    const nextFlags = { ...checkingStatus.value }
    for (const targetId of targetIds) {
      nextFlags[targetId] = true
    }
    checkingStatus.value = nextFlags
    try {
      const summaries = await checkProviderStatus(id)
      const byId = new Map(summaries.map((item) => [item.id, item]))
      providers.value = providers.value.map((provider) => {
        const match = byId.get(provider.id)
        if (!match) return provider
        return {
          ...provider,
          installed: match.installed,
          connectionStatus: match.connectionStatus,
          diagnosticState: match.diagnosticState,
          version: match.version ?? null,
          executablePath: match.executablePath ?? null,
          executableSource: match.executableSource ?? null,
          errorCategory: match.errorCategory ?? null,
          statusDetail: match.statusDetail ?? null,
          installHint: match.installHint ?? provider.installHint ?? null,
          connectHint: match.connectHint ?? provider.connectHint ?? null,
        }
      })
      return summaries
    } catch (err) {
      error.value = String(err)
      throw err
    } finally {
      const cleared = { ...checkingStatus.value }
      for (const targetId of targetIds) {
        cleared[targetId] = false
      }
      checkingStatus.value = cleared
    }
  }

  async function discover(id: string): Promise<DiscoverModelsResult> {
    discovering.value = { ...discovering.value, [id]: true }
    error.value = null
    try {
      const result = await discoverProviderModels(id)
      providers.value = providers.value.map((provider) =>
        provider.id === id ? { ...provider, models: result.models } : provider,
      )
      return result
    } catch (err) {
      error.value = String(err)
      throw err
    } finally {
      discovering.value = { ...discovering.value, [id]: false }
    }
  }

  async function discoverAllInstalled(force = false): Promise<void> {
    const targets = providers.value.filter(
      (provider) =>
        provider.installed &&
        provider.discovery != null &&
        (force || !discoveredOnce.value[provider.id]),
    )
    if (targets.length === 0) return
    const nextFlags = { ...discoveredOnce.value }
    for (const target of targets) {
      nextFlags[target.id] = true
    }
    discoveredOnce.value = nextFlags
    await Promise.allSettled(targets.map((target) => discover(target.id)))
  }

  async function save(config: ProviderConfig): Promise<ProviderConfig> {
    error.value = null
    try {
      const saved = await saveProvider(config)
      await Promise.all([load(), useRoster().load()])
      return saved
    } catch (err) {
      error.value = String(err)
      throw err
    }
  }

  async function remove(id: string): Promise<void> {
    error.value = null
    try {
      await deleteProvider(id)
      await Promise.all([load(), useRoster().load()])
    } catch (err) {
      error.value = String(err)
      throw err
    }
  }

  function inspect(command: string): Promise<InspectCliResult> {
    return inspectCli(command)
  }

  function buildPrompt(cliName: string, command: string, helpText: string): Promise<string> {
    return buildSetupPrompt(cliName, command, helpText)
  }

  function autoConfigure(cliName: string, command: string, helpText: string): Promise<ProviderConfig> {
    return autoConfigureProvider(cliName, command, helpText)
  }

  function testConfig(config: ProviderConfig, model?: string): Promise<TestProviderResult> {
    return testProviderConfig(config, model)
  }

  async function setEnabled(id: string, enabled: boolean, reason?: string | null): Promise<ProviderConfig> {
    const updated = await setProviderEnabled(id, enabled, reason)
    await load()
    return updated
  }

  function startLogin(id: string, flowId?: string | null, apiKey?: string | null): Promise<ProviderLoginState> {
    return startProviderLogin(id, flowId, apiKey)
  }

  function getLoginState(id: string): Promise<ProviderLoginState | null> {
    return getProviderLoginState(id)
  }

  function submitLoginCode(id: string, code: string): Promise<ProviderLoginState> {
    return submitProviderLoginCode(id, code)
  }

  function cancelLogin(id: string): Promise<ProviderLoginState> {
    return cancelProviderLogin(id)
  }

  async function logout(id: string): Promise<ProviderLogoutResult> {
    const result = await logoutProvider(id)
    await load()
    return result
  }

  function listEnv(id: string): Promise<ProviderEnvVarView[]> {
    return listProviderEnv(id)
  }

  async function setEnv(
    id: string,
    key: string,
    value: string,
    sensitive = false,
  ): Promise<ProviderEnvVarView> {
    const view = await setProviderEnv(id, key, value, sensitive)
    await checkStatus(id).catch(() => {})
    return view
  }

  async function deleteEnv(id: string, key: string): Promise<boolean> {
    const removed = await deleteProviderEnv(id, key)
    await checkStatus(id).catch(() => {})
    return removed
  }

  return {
    providers,
    loading,
    discovering,
    checkingStatus,
    error,
    discoveredOnce,
    setupOpen,
    setupInitialProvider,
    openSetup,
    openAddProvider,
    closeSetup,
    load,
    checkStatus,
    discover,
    discoverAllInstalled,
    save,
    remove,
    inspect,
    buildPrompt,
    autoConfigure,
    testConfig,
    setEnabled,
    startLogin,
    getLoginState,
    submitLoginCode,
    cancelLogin,
    logout,
    listEnv,
    setEnv,
    deleteEnv,
  }
})

export function registerProviderEvents(): void {
  onEvent('provider-disabled', () => void useProviders().load())
  onEvent('providers-changed', () => void useProviders().load())
}
