import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { useRoster } from '../team/useRoster'
import { readDismissedUpdates, writeDismissedUpdates } from './dismissedUpdates'
import { useProviderAutoUpdate } from './useProviderAutoUpdate'
import {
  autoConfigureProvider,
  buildSetupPrompt,
  cancelProviderLogin,
  checkProviderStatus,
  checkProviderUpdates,
  deleteProvider,
  deleteProviderEnv,
  discoverProviderModels,
  getProviderLoginState,
  inspectCli,
  installProviderUpdate,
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
  type InstallProviderUpdateResult,
  type ProviderConfig,
  type ProviderEnvVarView,
  type ProviderLoginState,
  type ProviderLogoutResult,
  type ProviderStatusSummary,
  type ProviderUpdateInfo,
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
  const updates = ref<ProviderUpdateInfo[]>([])
  const checkingUpdates = ref(false)
  const installingUpdates = ref<Record<string, boolean>>({})
  const updateErrors = ref<Record<string, string>>({})
  const dismissedUpdates = ref(readDismissedUpdates())
  const startupSyncStarted = ref(false)
  const setupOpen = ref(false)
  const runningChecks = new Map<string, Promise<ProviderStatusSummary[]>>()
  const verifiedCommands = new Set<string>()
  const setupInitialProvider = ref('')

  const autoUpdate = useProviderAutoUpdate()

  // Provedor bloqueado por falha some do aviso nas próximas aberturas, mas fica visível com o erro na sessão em que falhou.
  const availableUpdates = computed(() =>
    updates.value.filter(
      (item) => item.hasUpdate && (!autoUpdate.blockedIds.value.includes(item.id) || item.id in updateErrors.value),
    ),
  )
  const showUpdatePopup = computed(
    () => availableUpdates.value.some((item) => dismissedUpdates.value[item.id] !== item.latestVersion),
  )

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
      verifyPending()
    } catch (err) {
      error.value = String(err)
      throw err
    } finally {
      loading.value = false
    }
  }

  // A lista chega na hora; cada CLI ainda não executada nesta sessão é verificada em segundo plano.
  function verifyPending(): void {
    const pending = providers.value.filter((provider) => provider.installed && !verifiedCommands.has(provider.defaultCommand))
    void Promise.allSettled(pending.map((provider) => checkOne(provider.id)))
  }

  function checkOne(id: string): Promise<ProviderStatusSummary[]> {
    const running = runningChecks.get(id)
    if (running) return running
    const command = providers.value.find((provider) => provider.id === id)?.defaultCommand
    if (command) verifiedCommands.add(command)
    checkingStatus.value = { ...checkingStatus.value, [id]: true }
    const check = checkProviderStatus(id)
      .then((summaries) => {
        summaries.forEach(applyStatus)
        return summaries
      })
      .finally(() => {
        runningChecks.delete(id)
        checkingStatus.value = { ...checkingStatus.value, [id]: false }
      })
    runningChecks.set(id, check)
    return check
  }

  function applyStatus(status: ProviderStatusSummary): void {
    providers.value = providers.value.map((provider) =>
      provider.id !== status.id
        ? provider
        : {
            ...provider,
            installed: status.installed,
            connectionStatus: status.connectionStatus,
            diagnosticState: status.diagnosticState,
            version: status.version ?? null,
            executablePath: status.executablePath ?? null,
            executableSource: status.executableSource ?? null,
            errorCategory: status.errorCategory ?? null,
            statusDetail: status.statusDetail ?? null,
            installHint: status.installHint ?? provider.installHint ?? null,
            connectHint: status.connectHint ?? provider.connectHint ?? null,
          },
    )
  }

  // Um pedido por provedor: cada linha se atualiza quando a própria CLI responde, sem esperar a mais lenta.
  async function checkStatus(id?: string): Promise<ProviderStatusSummary[]> {
    const ids = id ? [id] : providers.value.map((provider) => provider.id)
    try {
      return (await Promise.all(ids.map(checkOne))).flat()
    } catch (err) {
      error.value = String(err)
      throw err
    }
  }

  async function discover(id: string): Promise<DiscoverModelsResult> {
    discovering.value = { ...discovering.value, [id]: true }
    error.value = null
    try {
      const result = await discoverProviderModels(id)
      // A descoberta também preenche níveis, modelo padrão e modelos grátis no backend.
      const discovered = (await listProviders()).find((provider) => provider.id === id)
      if (discovered) {
        const { models, freeModels, defaultModel, tiers } = discovered
        providers.value = providers.value.map((provider) =>
          provider.id === id ? { ...provider, models, freeModels, defaultModel, tiers } : provider,
        )
      }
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

  async function checkUpdates(id?: string): Promise<ProviderUpdateInfo[]> {
    checkingUpdates.value = true
    try {
      const result = await checkProviderUpdates(id)
      if (!id) {
        updates.value = result
      } else {
        const byId = new Map(result.map((entry) => [entry.id, entry]))
        const merged = updates.value.map((entry) => byId.get(entry.id) ?? entry)
        for (const entry of result) {
          if (!merged.some((item) => item.id === entry.id)) {
            merged.push(entry)
          }
        }
        updates.value = merged
      }
      await autoUpdate.releaseUpToDate(result.filter((item) => !item.hasUpdate).map((item) => item.id))
      return result
    } finally {
      checkingUpdates.value = false
    }
  }

  async function installUpdate(id: string): Promise<InstallProviderUpdateResult> {
    installingUpdates.value = { ...installingUpdates.value, [id]: true }
    const nextErrors = { ...updateErrors.value }
    delete nextErrors[id]
    updateErrors.value = nextErrors
    try {
      const result = await installProviderUpdate(id)
      if (result.ok) {
        updates.value = updates.value.map((entry) =>
          entry.id === id
            ? {
                ...entry,
                currentVersion: result.currentVersion ?? entry.latestVersion,
                hasUpdate: false,
                error: null,
              }
            : entry,
        )
        await Promise.allSettled([load(), checkStatus(id)])
      } else {
        updateErrors.value = {
          ...updateErrors.value,
          [id]: result.error || result.output || 'Update failed',
        }
        // Se a gravação falhar, o aviso só volta na próxima abertura: não vale esconder o erro da instalação.
        await autoUpdate.block(id).catch(() => {})
      }
      return result
    } catch (err) {
      updateErrors.value = { ...updateErrors.value, [id]: String(err) }
      throw err
    } finally {
      installingUpdates.value = { ...installingUpdates.value, [id]: false }
    }
  }

  async function installAllUpdates(): Promise<void> {
    const targets = availableUpdates.value.filter((item) => !(item.id in updateErrors.value)).map((item) => item.id)
    for (const id of targets) {
      await installUpdate(id).catch(() => {})
    }
  }

  function dismissUpdatePopup(): void {
    dismissedUpdates.value = {
      ...dismissedUpdates.value,
      ...Object.fromEntries(availableUpdates.value.map((item) => [item.id, item.latestVersion])),
    }
    writeDismissedUpdates(dismissedUpdates.value)
  }

  async function startStartupSync(): Promise<void> {
    if (startupSyncStarted.value) return
    startupSyncStarted.value = true
    try {
      await load()
      await checkStatus().catch(() => {})
      void discoverAllInstalled().catch(() => {})
      await autoUpdate.load().catch(() => {})
      if (autoUpdate.enabled.value) void checkUpdates().catch(() => {})
    } catch {
      // Falha pontual no startup não deve travar a UI.
    }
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
    updates,
    availableUpdates,
    checkingUpdates,
    installingUpdates,
    updateErrors,
    showUpdatePopup,
    setupOpen,
    setupInitialProvider,
    openSetup,
    openAddProvider,
    closeSetup,
    load,
    checkStatus,
    discover,
    discoverAllInstalled,
    checkUpdates,
    installUpdate,
    installAllUpdates,
    dismissUpdatePopup,
    startStartupSync,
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
