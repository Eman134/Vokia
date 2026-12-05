<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiDeleteButton from '../../ui/UiDeleteButton.vue'
import UiEditButton from '../../ui/UiEditButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiCombobox from '../../ui/UiCombobox.vue'
import UiCommandBlock from '../../ui/UiCommandBlock.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { trapFocus } from '../backlog/dialogFocus'
import type {
  InspectCliResult,
  ProviderConfig,
  ProviderWithStatus,
  TestProviderResult,
  ToolTransport,
} from './providersApi'
import { SETUP_ADD_PROVIDER_TOKEN, useProviders } from './useProviders'
import { useRoster } from '../team/useRoster'
import type { ModelTier } from '../team/teamApi'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const { t } = useI18n()

const TRANSPORT_LABELS = computed<Record<ToolTransport, string>>(() => ({
  'mcp-native': t('providers.setup.transportMcp'),
  'vokia-cli': t('providers.setup.transportVokiaCli'),
  none: t('providers.setup.transportNone'),
}))

function effectiveTransport(provider: ProviderConfig): ToolTransport {
  if (provider.toolTransport === 'none') return 'none'
  if (
    provider.protocol === 'claude-live' ||
    provider.protocol === 'codex-app-server' ||
    provider.protocol === 'codex-jsonl' ||
    provider.protocol === 'acp'
  ) {
    return 'mcp-native'
  }
  return 'vokia-cli'
}

const providersStore = useProviders()
const roster = useRoster()
const directMode = computed(() => providersStore.setupInitialProvider.trim() !== '')
const originalEditTiers = ref<{ basic: string; intermediate: string; advanced: string } | null>(null)
const confirmApplyTiers = ref<{ changed: ModelTier[] } | null>(null)
const TIER_LABELS = computed<Record<ModelTier, string>>(() => ({
  basic: t('providers.tierBasic'),
  intermediate: t('providers.tierIntermediate'),
  advanced: t('providers.tierAdvanced'),
}))
const titleId = useId()
const editTitleId = useId()
const addTitleId = useId()
const removeTitleId = useId()

const dialog = ref<HTMLElement>()
const editDialog = ref<HTMLElement>()
const addDialog = ref<HTMLElement>()
const removeDialog = ref<HTMLElement>()
const previousFocus = ref<HTMLElement | null>(null)

const actionError = ref<string | null>(null)
const listTestResults = ref<Record<string, TestProviderResult | null>>({})
const testingId = ref<string | null>(null)

// Modal dedicado: Editar provedor existente
const editingDraft = ref<ProviderConfig | null>(null)
const editDiscoverWarning = ref<string | null>(null)
const editTestResult = ref<TestProviderResult | null>(null)
const testingEdit = ref(false)
const savingEdit = ref(false)

// Modal dedicado: Remover provedor
const removingProvider = ref<ProviderWithStatus | null>(null)
const removing = ref(false)

// Modal dedicado: Novo provedor / Auto-setup
const addOpen = ref(false)
const cliName = ref('')
const cliCommand = ref('')
const inspectConfirmed = ref(false)
const inspecting = ref(false)
const inspectResult = ref<InspectCliResult | null>(null)
const generatingPrompt = ref(false)
const setupPrompt = ref('')
const copiedPrompt = ref(false)
const autoConfiguring = ref(false)
const jsonInput = ref('')
const jsonError = ref<string | null>(null)
const addDraft = ref<ProviderConfig>(createEmptyConfig())
const addTestResult = ref<TestProviderResult | null>(null)
const testingAdd = ref(false)
const savingAdd = ref(false)

function createEmptyConfig(): ProviderConfig {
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

function cloneConfig(provider: ProviderWithStatus): ProviderConfig {
  return {
    ...provider,
    models: [...provider.models],
    tiers: { ...provider.tiers },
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

watch(
  () => providersStore.setupOpen,
  async (open) => {
    if (!open) return
    previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
    actionError.value = null
    editingDraft.value = null
    removingProvider.value = null
    addOpen.value = false

    const initial = providersStore.setupInitialProvider.trim()
    if (initial === SETUP_ADD_PROVIDER_TOKEN) {
      openAddModal('')
    } else if (initial) {
      const normalized = initial.toLowerCase()
      const preloaded = providersStore.providers.find(
        (p) => p.id.toLowerCase() === normalized || p.label.toLowerCase() === normalized,
      )
      if (preloaded) {
        void openEditModal(preloaded)
      }
    }

    try {
      await providersStore.load()
    } catch {
      // erro já registrado em providersStore.error
    }

    if (initial === SETUP_ADD_PROVIDER_TOKEN) {
      if (!addOpen.value) openAddModal('')
      return
    }
    if (initial) {
      if (!editingDraft.value) {
        const normalized = initial.toLowerCase()
        const existing = providersStore.providers.find(
          (p) => p.id.toLowerCase() === normalized || p.label.toLowerCase() === normalized,
        )
        if (existing) {
          openEditModal(existing)
          return
        }
        openAddModal(initial)
      }
      return
    }

    await nextTick()
    dialog.value?.focus()
  },
)

function closeMain(): void {
  if (savingEdit.value || savingAdd.value || removing.value) return
  editingDraft.value = null
  removingProvider.value = null
  addOpen.value = false
  providersStore.closeSetup()
  previousFocus.value?.focus()
}

function formatTestError(result: TestProviderResult): string {
  if (result.errorKind === 'model-unavailable') {
    return t('providers.setup.errorModelUnavailable', { detail: result.errorMessage ?? t('providers.setup.noDetails') })
  }
  if (result.errorKind === 'limit') {
    return t('providers.setup.errorLimit', { detail: result.errorMessage ?? t('providers.setup.tryAnotherProvider') })
  }
  return result.errorMessage ?? t('providers.setup.errorTestFailed')
}

async function testFromList(provider: ProviderWithStatus): Promise<void> {
  testingId.value = provider.id
  actionError.value = null
  try {
    const model = provider.tiers.intermediate || provider.defaultModel || provider.models[0] || undefined
    const result = await providersStore.testConfig(provider, model)
    listTestResults.value = { ...listTestResults.value, [provider.id]: result }
  } catch (err) {
    actionError.value = String(err)
  } finally {
    testingId.value = null
  }
}

async function openEditModal(provider: ProviderWithStatus): Promise<void> {
  const cloned = cloneConfig(provider)
  cloned.toolTransport = effectiveTransport(provider)
  editingDraft.value = cloned
  originalEditTiers.value = { ...cloned.tiers }
  confirmApplyTiers.value = null
  editDiscoverWarning.value = null
  editTestResult.value = null
  actionError.value = null
  await nextTick()
  editDialog.value?.focus()
}

function closeEditModal(): void {
  if (savingEdit.value) return
  editingDraft.value = null
  if (directMode.value) closeMain()
}

async function refreshEditModels(): Promise<void> {
  if (!editingDraft.value) return
  editDiscoverWarning.value = null
  try {
    const result = await providersStore.discover(editingDraft.value.id)
    editingDraft.value.models = [...result.models]
    if (result.warning) {
      editDiscoverWarning.value = result.warning
    }
  } catch (err) {
    actionError.value = String(err)
  }
}

async function testEditDraft(): Promise<void> {
  if (!editingDraft.value) return
  testingEdit.value = true
  editTestResult.value = null
  try {
    const model =
      editingDraft.value.tiers.intermediate ||
      editingDraft.value.defaultModel ||
      editingDraft.value.models[0] ||
      undefined
    editTestResult.value = await providersStore.testConfig(editingDraft.value, model)
  } catch (err) {
    actionError.value = String(err)
  } finally {
    testingEdit.value = false
  }
}

async function commitEditSave(applyToAgents: boolean): Promise<void> {
  if (!editingDraft.value) return
  const draft = editingDraft.value
  const changed = confirmApplyTiers.value?.changed ?? []
  confirmApplyTiers.value = null
  savingEdit.value = true
  actionError.value = null
  try {
    await providersStore.save(draft)
    if (applyToAgents && changed.length > 0) {
      for (const agent of roster.agents) {
        const tier = agent.modelTier
        if (!tier || !changed.includes(tier)) continue
        if (agent.cli !== draft.id && !agent.followDefaultLlm) continue
        const nextModel = draft.tiers[tier]?.trim()
        if (!nextModel) continue
        if (agent.builtin) {
          await roster.updateBuiltin(agent.id, { cli: draft.id, modelTier: tier, model: nextModel })
        } else {
          await roster.update(agent.id, {
            name: agent.name,
            role: agent.role,
            avatar: agent.avatar,
            cli: draft.id,
            modelTier: tier,
            model: nextModel,
            reasoningEffort: agent.reasoningEffort ?? null,
            command: agent.command,
            followDefaultLlm: agent.followDefaultLlm,
            fallback: agent.fallback,
            title: agent.title ?? null,
            description: agent.description ?? null,
            chatColor: agent.chatColor ?? null,
            extraDirs: agent.extraDirs ?? [],
          })
        }
      }
    }
    editingDraft.value = null
  } catch (err) {
    actionError.value = String(err)
  } finally {
    savingEdit.value = false
  }
}

async function saveEditDraft(): Promise<void> {
  if (!editingDraft.value) return
  const tiers: ModelTier[] = ['basic', 'intermediate', 'advanced']
  const changed = tiers.filter(
    (tier) => (editingDraft.value!.tiers[tier] ?? '').trim() !== (originalEditTiers.value?.[tier] ?? '').trim(),
  )
  if (changed.length > 0 && roster.agents.length > 0) {
    confirmApplyTiers.value = { changed }
    return
  }
  await commitEditSave(false)
}

async function openRemoveModal(provider: ProviderWithStatus): Promise<void> {
  removingProvider.value = provider
  actionError.value = null
  await nextTick()
  removeDialog.value?.focus()
}

function closeRemoveModal(): void {
  if (removing.value) return
  removingProvider.value = null
  if (directMode.value) closeMain()
}

async function confirmRemove(): Promise<void> {
  if (!removingProvider.value) return
  removing.value = true
  actionError.value = null
  try {
    await providersStore.remove(removingProvider.value.id)
    removingProvider.value = null
  } catch (err) {
    actionError.value = String(err)
  } finally {
    removing.value = false
  }
}

async function openAddModal(initial = ''): Promise<void> {
  cliName.value = initial
  cliCommand.value = initial
  inspectConfirmed.value = false
  inspectResult.value = null
  setupPrompt.value = ''
  copiedPrompt.value = false
  jsonInput.value = ''
  jsonError.value = null
  addDraft.value = createEmptyConfig()
  addTestResult.value = null
  addOpen.value = true
  await nextTick()
  addDialog.value?.focus()
}

function closeAddModal(): void {
  if (savingAdd.value) return
  addOpen.value = false
  if (directMode.value) closeMain()
}

const canInspect = computed(() => cliCommand.value.trim() !== '' && inspectConfirmed.value && !inspecting.value)

async function runInspect(): Promise<void> {
  if (!canInspect.value) return
  inspecting.value = true
  actionError.value = null
  try {
    inspectResult.value = await providersStore.inspect(cliCommand.value.trim())
  } catch (err) {
    actionError.value = String(err)
  } finally {
    inspecting.value = false
  }
}

async function runBuildPrompt(): Promise<void> {
  if (!cliName.value.trim() || !cliCommand.value.trim()) return
  generatingPrompt.value = true
  actionError.value = null
  copiedPrompt.value = false
  try {
    setupPrompt.value = await providersStore.buildPrompt(
      cliName.value.trim(),
      cliCommand.value.trim(),
      inspectResult.value?.helpText ?? '',
    )
  } catch (err) {
    actionError.value = String(err)
  } finally {
    generatingPrompt.value = false
  }
}

async function copyPrompt(): Promise<void> {
  if (!setupPrompt.value) return
  try {
    await navigator.clipboard.writeText(setupPrompt.value)
    copiedPrompt.value = true
  } catch (err) {
    actionError.value = t('providers.setup.copyError', { error: String(err) })
  }
}

function applyConfigToAddDraft(config: ProviderConfig): void {
  addDraft.value = {
    ...createEmptyConfig(),
    ...config,
    tiers: { ...createEmptyConfig().tiers, ...config.tiers },
  }
  jsonInput.value = JSON.stringify(addDraft.value, null, 2)
  jsonError.value = null
}

async function runAutoConfigure(): Promise<void> {
  if (!cliName.value.trim() || !cliCommand.value.trim()) return
  autoConfiguring.value = true
  actionError.value = null
  try {
    const config = await providersStore.autoConfigure(
      cliName.value.trim(),
      cliCommand.value.trim(),
      inspectResult.value?.helpText ?? '',
    )
    applyConfigToAddDraft(config)
  } catch (err) {
    actionError.value = String(err)
  } finally {
    autoConfiguring.value = false
  }
}

function parseAndApplyJson(): boolean {
  jsonError.value = null
  const raw = jsonInput.value.trim()
  if (!raw) return true
  try {
    const parsed = JSON.parse(raw) as Partial<ProviderConfig>
    if (!parsed || typeof parsed !== 'object' || !parsed.id || !parsed.defaultCommand) {
      jsonError.value = t('providers.setup.invalidJsonMissing')
      return false
    }
    applyConfigToAddDraft(parsed as ProviderConfig)
    return true
  } catch (err) {
    jsonError.value = t('providers.setup.invalidJsonParse', { error: String(err) })
    return false
  }
}

const canTestAndSaveAdd = computed(
  () =>
    addDraft.value.id.trim() !== '' &&
    addDraft.value.defaultCommand.trim() !== '' &&
    !testingAdd.value &&
    !savingAdd.value,
)

async function testAndSaveAdd(): Promise<void> {
  if (jsonInput.value.trim() !== '' && !parseAndApplyJson()) return
  if (!canTestAndSaveAdd.value) return

  testingAdd.value = true
  addTestResult.value = null
  actionError.value = null
  try {
    const modelToTest = addDraft.value.tiers.intermediate || addDraft.value.defaultModel || undefined
    const result = await providersStore.testConfig(addDraft.value, modelToTest)
    addTestResult.value = result
    if (!result.ok) return

    savingAdd.value = true
    await providersStore.save(addDraft.value)
    addOpen.value = false
  } catch (err) {
    actionError.value = String(err)
  } finally {
    testingAdd.value = false
    savingAdd.value = false
  }
}

async function saveAddWithoutTest(): Promise<void> {
  if (jsonInput.value.trim() !== '' && !parseAndApplyJson()) return
  if (!addDraft.value.id.trim() || !addDraft.value.defaultCommand.trim()) return
  savingAdd.value = true
  actionError.value = null
  try {
    await providersStore.save(addDraft.value)
    addOpen.value = false
  } catch (err) {
    actionError.value = String(err)
  } finally {
    savingAdd.value = false
  }
}
</script>

<template>
  <div
    v-if="providersStore.setupOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
    @click.self="closeMain()"
  >
    <section
      v-if="!editingDraft && !addOpen && !removingProvider && !directMode"
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      data-testid="provider-setup-dialog"
      tabindex="-1"
      class="flex max-h-[88vh] w-145 max-w-full flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper"
      @keydown.esc.stop="closeMain()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <header class="flex items-center justify-between gap-3">
        <div>
          <h2 :id="titleId" class="text-control font-bold text-ink">{{ t('providers.setup.title') }}</h2>
          <p class="text-caption text-muted">{{ t('providers.setup.subtitle') }}</p>
        </div>
        <div class="flex items-center gap-2">
          <UiCreateButton @press="openAddModal()">{{ t('providers.setup.newProvider') }}</UiCreateButton>
          <UiCloseButton @press="closeMain()" />
        </div>
      </header>

      <UiNotice
        v-if="actionError || providersStore.error"
        :text="(actionError ?? providersStore.error)!"
        @close="actionError = null"
      />

      <UiSkeleton v-if="providersStore.loading" type="list-item-avatar" :count="4" class="py-2" />

      <ul v-else class="flex flex-col divide-y divide-line rounded-md border border-line bg-surface">
        <li
          v-for="provider in providersStore.providers"
          :key="provider.id"
          class="flex flex-col gap-2 px-4 py-3"
        >
          <div class="flex items-center justify-between gap-3">
            <div class="flex min-w-0 items-center gap-2.5">
              <span
                class="size-2 shrink-0 rounded-full"
                :class="provider.installed ? 'bg-ok' : 'bg-faint'"
                aria-hidden="true"
              />
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <span class="truncate text-control font-semibold text-ink">{{ provider.label }}</span>
                  <span
                    class="inline-flex h-5 items-center rounded-sm px-2 text-small font-medium"
                    :class="provider.installed ? 'bg-ok-soft text-ok' : 'bg-surface-2 text-muted'"
                  >
                    {{ provider.installed ? t('providers.setup.installed') : t('providers.status.missing') }}
                  </span>
                  <span
                    data-testid="provider-tool-transport"
                    class="inline-flex h-5 items-center rounded-sm bg-surface-2 px-2 text-small font-medium text-muted"
                  >
                    {{ TRANSPORT_LABELS[effectiveTransport(provider)] }}
                  </span>
                </div>
                <p class="truncate text-small text-muted">
                  <code class="font-mono">{{ provider.defaultCommand }}</code>
                  · {{ provider.tiers.intermediate || provider.defaultModel }}
                </p>
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <UiButton
                variant="quiet"
                size="sm"
                :disabled="testingId === provider.id"
                @press="testFromList(provider)"
              >
                {{ testingId === provider.id ? t('providers.testing') : t('settings.sections.agents.test') }}
              </UiButton>
              <UiEditButton @press="openEditModal(provider)" />
              <UiDeleteButton
                v-if="!provider.builtinSeed && provider.id !== 'claude'"
                :label="t('providers.remove')"
                @press="openRemoveModal(provider)"
              />
            </div>
          </div>

          <p
            v-if="listTestResults[provider.id]"
            class="text-small"
            :class="listTestResults[provider.id]!.ok ? 'text-ok' : 'text-danger'"
          >
            {{
              listTestResults[provider.id]!.ok
                ? t('providers.setup.connectionOk', { ms: listTestResults[provider.id]!.latencyMs })
                : formatTestError(listTestResults[provider.id]!)
            }}
          </p>
        </li>
      </ul>
    </section>

    <!-- Modal dedicado: Editar provedor -->
    <div
      v-if="editingDraft"
      class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
      @click.self="closeEditModal()"
    >
      <section
        ref="editDialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="editTitleId"
        tabindex="-1"
        class="flex max-h-[85vh] w-130 max-w-full flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper"
        @keydown.esc.stop="closeEditModal()"
        @keydown.tab="trapFocus($event, editDialog)"
      >
        <div class="flex items-center justify-between gap-3">
          <div>
            <h3 :id="editTitleId" class="text-control font-bold text-ink">{{ t('providers.setup.editTitle', { label: editingDraft.label }) }}</h3>
            <p class="font-mono text-small text-muted">{{ editingDraft.defaultCommand }}</p>
          </div>
          <UiCloseButton @press="closeEditModal()" />
        </div>

        <div class="flex flex-col gap-3">
          <label class="flex flex-col gap-1.5">
            <span class="text-label font-medium text-muted">{{ t('providers.tierBasic') }}</span>
            <UiCombobox
              v-model="editingDraft.tiers.basic"
              :options="editingDraft.models"
              :loading="Boolean(providersStore.discovering[editingDraft.id])"
              show-refresh
              :refresh-label="t('providers.refresh')"
              :placeholder="t('providers.setup.basicPlaceholder')"
              @refresh="refreshEditModels()"
            />
          </label>
          <label class="flex flex-col gap-1.5">
            <span class="text-label font-medium text-muted">{{ t('providers.tierIntermediate') }}</span>
            <UiCombobox
              v-model="editingDraft.tiers.intermediate"
              :options="editingDraft.models"
              :placeholder="t('providers.setup.intermediatePlaceholder')"
            />
          </label>
          <label class="flex flex-col gap-1.5">
            <span class="text-label font-medium text-muted">{{ t('providers.tierAdvanced') }}</span>
            <UiCombobox
              v-model="editingDraft.tiers.advanced"
              :options="editingDraft.models"
              :placeholder="t('providers.setup.advancedPlaceholder')"
            />
          </label>
        </div>

        <p v-if="editDiscoverWarning" class="text-small text-warn-text">{{ editDiscoverWarning }}</p>

        <p
          v-if="editTestResult"
          class="text-small"
          :class="editTestResult.ok ? 'text-ok' : 'text-danger'"
        >
          {{ editTestResult.ok ? t('providers.setup.connectionOk', { ms: editTestResult.latencyMs }) : formatTestError(editTestResult) }}
        </p>

        <div class="flex items-center justify-between gap-2 border-t border-line pt-3">
          <UiButton variant="quiet" size="lg" :disabled="testingEdit" @press="testEditDraft()">
            {{ testingEdit ? t('providers.testing') : t('settings.sections.agents.test') }}
          </UiButton>
          <div class="flex items-center gap-2">
            <UiButton variant="quiet" size="lg" @press="closeEditModal()">{{ t('common.cancel') }}</UiButton>
            <UiButton variant="primary" size="lg" :disabled="savingEdit" @press="saveEditDraft()">
              {{ savingEdit ? t('common.saving') : t('common.save') }}
            </UiButton>
          </div>
        </div>
      </section>
    </div>

    <!-- Modal dedicado: Confirmar aplicação de nível aos agentes -->
    <div
      v-if="confirmApplyTiers && editingDraft"
      class="fixed inset-0 z-70 flex items-center justify-center bg-overlay p-4"
      @mousedown.self="confirmApplyTiers = null"
    >
      <section
        role="dialog"
        aria-modal="true"
        class="flex w-full max-w-md flex-col gap-4 rounded-lg border border-line bg-surface p-5 shadow-paper"
      >
        <div class="flex items-start justify-between gap-2">
          <h3 class="text-control font-bold text-ink">{{ t('providers.setup.applyTiersTitle') }}</h3>
          <UiCloseButton @press="confirmApplyTiers = null" />
        </div>
        <p class="text-caption leading-relaxed text-muted">
          {{ t('providers.setup.applyTiersBody', { tiers: confirmApplyTiers.changed.map((tier) => TIER_LABELS[tier]).join(', '), label: editingDraft.label }) }}
        </p>
        <div class="flex flex-wrap justify-end gap-2">
          <UiButton variant="quiet" size="sm" :disabled="savingEdit" @press="commitEditSave(false)">
            {{ t('providers.setup.applyTiersNo') }}
          </UiButton>
          <UiButton variant="primary" size="sm" :disabled="savingEdit" @press="commitEditSave(true)">
            {{ savingEdit ? t('providers.setup.applying') : t('providers.setup.applyTiersYes') }}
          </UiButton>
        </div>
      </section>
    </div>

    <!-- Modal dedicado: Confirmar remoção -->
    <div
      v-if="removingProvider"
      class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
      @click.self="closeRemoveModal()"
    >
      <section
        ref="removeDialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="removeTitleId"
        tabindex="-1"
        class="flex w-100 max-w-full flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper"
        @keydown.esc.stop="closeRemoveModal()"
        @keydown.tab="trapFocus($event, removeDialog)"
      >
        <h3 :id="removeTitleId" class="text-control font-bold text-ink">
          {{ t('providers.setup.removeTitle', { label: removingProvider.label }) }}
        </h3>
        <p class="text-caption text-muted">
          {{ t('providers.setup.removeBody') }}
        </p>
        <div class="flex justify-end gap-2">
          <UiButton variant="quiet" size="lg" :disabled="removing" @press="closeRemoveModal()">{{ t('common.cancel') }}</UiButton>
          <UiButton variant="danger" size="lg" :disabled="removing" @press="confirmRemove()">
            {{ removing ? t('providers.removing') : t('providers.remove') }}
          </UiButton>
        </div>
      </section>
    </div>

    <!-- Modal dedicado: Novo provedor / Auto-setup -->
    <div
      v-if="addOpen"
      class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
      @click.self="closeAddModal()"
    >
      <section
        ref="addDialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="addTitleId"
        tabindex="-1"
        class="flex max-h-[88vh] w-145 max-w-full flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper"
        @keydown.esc.stop="closeAddModal()"
        @keydown.tab="trapFocus($event, addDialog)"
      >
        <div class="flex items-center justify-between gap-3">
          <h3 :id="addTitleId" class="text-control font-bold text-ink">{{ t('providers.setup.addTitle') }}</h3>
          <UiCloseButton @press="closeAddModal()" />
        </div>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <UiField v-model="cliName" :label="t('providers.setup.providerName')" :hint="t('providers.setup.exampleGemini')" />
          <UiField v-model="cliCommand" :label="t('providers.setup.baseCommand')" :hint="t('providers.setup.exampleGemini')" />
        </div>

        <label class="flex items-center gap-2 text-caption text-ink">
          <input v-model="inspectConfirmed" type="checkbox" class="accent-accent" />
          <span>{{ t('providers.setup.confirmHelpPre') }} <code class="font-mono">--help</code> {{ t('providers.setup.confirmHelpPost') }}</span>
        </label>

        <div class="flex flex-wrap items-center gap-2">
          <UiButton
            data-testid="setup-inspect-btn"
            variant="quiet"
            size="sm"
            :disabled="!canInspect"
            @press="runInspect()"
          >
            {{ inspecting ? t('providers.setup.inspecting') : t('providers.setup.inspectCli') }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            :disabled="generatingPrompt || !cliName.trim() || !cliCommand.trim()"
            @press="runBuildPrompt()"
          >
            {{ generatingPrompt ? t('providers.setup.generating') : t('providers.setup.buildPrompt') }}
          </UiButton>
          <UiButton
            data-testid="setup-auto-btn"
            variant="approve"
            size="sm"
            :disabled="autoConfiguring || !cliName.trim() || !cliCommand.trim()"
            @press="runAutoConfigure()"
          >
            {{ autoConfiguring ? t('providers.setup.configuring') : t('providers.setup.autoConfigure') }}
          </UiButton>
        </div>

        <div v-if="inspectResult" class="flex flex-col gap-1.5 rounded-md border border-line bg-surface-2 p-3">
          <span class="text-caption font-medium" :class="inspectResult.found ? 'text-ok' : 'text-warn-text'">
            {{
              inspectResult.found
                ? t('providers.setup.foundExecutable', { path: inspectResult.programPath ?? cliCommand })
                : t('providers.setup.executableNotFound')
            }}
          </span>
          <UiCommandBlock v-if="inspectResult.helpText" class="max-h-32 overflow-y-auto" :command="inspectResult.helpText" />
        </div>

        <div v-if="setupPrompt" class="flex flex-col gap-2">
          <div class="flex items-center justify-between">
            <span class="text-label font-medium text-muted">{{ t('providers.setup.autoConfigPromptLabel') }}</span>
            <UiButton data-testid="setup-copy-prompt-btn" variant="quiet" size="sm" @press="copyPrompt()">
              {{ copiedPrompt ? t('providers.setup.copied') : t('providers.setup.copyPrompt') }}
            </UiButton>
          </div>
          <UiCommandBlock class="max-h-36 overflow-y-auto" :command="setupPrompt" />
        </div>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-label font-medium text-muted">
            <span>{{ t('providers.setup.pasteJsonLabel') }}</span>
            <button type="button" class="cursor-pointer text-accent hover:underline" @click="parseAndApplyJson()">
              {{ t('providers.setup.applyJson') }}
            </button>
          </span>
          <textarea
            v-model="jsonInput"
            rows="3"
            placeholder='{"id": "gemini", "label": "Gemini CLI", "protocol": "generic-cli", "defaultCommand": "gemini", ...}'
            class="w-full rounded-md border border-line bg-surface p-2.5 font-mono text-small text-ink placeholder:text-faint" :class="INK_FOCUS_CLASSES"
          />
          <span v-if="jsonError" role="alert" class="text-small text-danger">{{ jsonError }}</span>
        </label>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <UiField v-model="addDraft.id" :label="t('providers.setup.fieldId')" />
          <UiField v-model="addDraft.label" :label="t('providers.setup.fieldName')" />
          <UiField v-model="addDraft.defaultCommand" :label="t('providers.setup.fieldCommand')" />
        </div>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <UiField v-model="addDraft.tiers.basic" :label="t('providers.tierBasic')" />
          <UiField v-model="addDraft.tiers.intermediate" :label="t('providers.tierIntermediate')" />
          <UiField v-model="addDraft.tiers.advanced" :label="t('providers.tierAdvanced')" />
        </div>

        <p
          v-if="addTestResult"
          class="text-caption"
          :class="addTestResult.ok ? 'text-ok' : 'text-danger'"
        >
          {{ addTestResult.ok ? t('providers.testOk', { ms: addTestResult.latencyMs }) : formatTestError(addTestResult) }}
        </p>

        <div class="flex flex-wrap justify-end gap-2 border-t border-line pt-3">
          <UiButton variant="quiet" size="lg" @press="closeAddModal()">{{ t('common.cancel') }}</UiButton>
          <UiButton
            v-if="addTestResult && !addTestResult.ok"
            variant="quiet"
            size="lg"
            :disabled="savingAdd"
            @press="saveAddWithoutTest()"
          >
            {{ t('providers.setup.saveAnyway') }}
          </UiButton>
          <UiButton
            data-testid="setup-test-save-btn"
            variant="primary"
            size="lg"
            :disabled="!canTestAndSaveAdd"
            @press="testAndSaveAdd()"
          >
            {{ testingAdd ? t('providers.testing') : savingAdd ? t('common.saving') : t('providers.setup.testAndSave') }}
          </UiButton>
        </div>
      </section>
    </div>
  </div>
</template>
