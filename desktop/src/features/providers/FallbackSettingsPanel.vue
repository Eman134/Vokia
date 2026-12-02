<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiDeleteButton from '../../ui/UiDeleteButton.vue'
import UiEditButton from '../../ui/UiEditButton.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { OverrideReason } from '../team/events'
import type { ModelTier, ReasoningEffort } from '../team/teamApi'
import { EFFORT_LABELS, REASONING_EFFORT_OPTIONS, normalizeReasoningEffort } from './providerModelCatalog'
import { useActiveLlm, type FallbackChainItem } from './useActiveLlm'
import { useProviders } from './useProviders'

type TargetMode = 'tier' | 'model'

const PANEL_CLASSES = 'flex flex-col gap-5 rounded-md border border-line bg-surface p-5'
const CARD_CLASSES = 'rounded-md border border-line bg-surface-2/50 p-3.5'
const STEP_CARD_CLASSES = 'rounded-md border border-line bg-surface p-3 transition-colors'
const CHIP_BASE_CLASSES = `cursor-pointer rounded-md border px-2.5 py-1 text-small font-medium transition-colors ${INK_FOCUS_CLASSES}`
const CHIP_ACTIVE_CLASSES = 'border-accent bg-accent-soft text-accent'
const CHIP_IDLE_CLASSES = 'border-line bg-surface text-muted hover:bg-hover hover:text-ink'
const INPUT_CLASSES = `h-8 rounded-md border border-line bg-surface px-2.5 text-control text-ink ${INK_FOCUS_CLASSES}`

const { t } = useI18n()

const TIER_OPTIONS = computed((): readonly { label: string; value: ModelTier }[] => [
  { label: t('providers.tierBasic'), value: 'basic' },
  { label: t('providers.tierIntermediate'), value: 'intermediate' },
  { label: t('providers.tierAdvanced'), value: 'advanced' },
])

const TIER_LABELS = computed((): Record<ModelTier, string> => ({
  basic: t('providers.tierBasic'),
  intermediate: t('providers.tierIntermediate'),
  advanced: t('providers.tierAdvanced'),
}))

const MODE_OPTIONS = computed((): readonly { label: string; value: TargetMode }[] => [
  { label: t('providers.modeByTier'), value: 'tier' },
  { label: t('providers.modeSpecificModel'), value: 'model' },
])

const EFFORT_SELECT_OPTIONS = computed((): readonly { label: string; value: string }[] => [
  { label: t('providers.defaultProviderEffort'), value: '' },
  ...REASONING_EFFORT_OPTIONS.map((opt) => ({ label: opt.label, value: opt.value })),
])

const COOLDOWN_PRESETS: readonly { label: string; secs: number }[] = [
  { label: '1 min', secs: 60 },
  { label: '2 min', secs: 120 },
  { label: '5 min', secs: 300 },
  { label: '15 min', secs: 900 },
]

const REASON_LABELS = computed((): Record<OverrideReason, string> => ({
  'usage-limit': t('providers.reasonUsageLimit'),
  'model-unavailable': t('providers.reasonModelUnavailable'),
  'manual-temp': t('providers.reasonManualTemp'),
}))

const providersStore = useProviders()
const activeLlm = useActiveLlm()

const enabled = ref(true)
const cooldownSecs = ref(300)
const chain = ref<FallbackChainItem[]>([])
const expandedIndex = ref<number | null>(null)
const dragFromIndex = ref<number | null>(null)
const dragOverIndex = ref<number | null>(null)

const newCli = ref('')
const newMode = ref<TargetMode>('tier')
const newTier = ref<ModelTier>('intermediate')
const newModel = ref('')
const newEffort = ref('')

const initialLoading = ref(true)
const saving = ref(false)
const feedbackMsg = ref<string | null>(null)
const feedbackError = ref<string | null>(null)

function syncFromStore(): void {
  enabled.value = activeLlm.fallback.enabled
  cooldownSecs.value = activeLlm.fallback.cooldownSecs
  chain.value = activeLlm.fallback.chain.map((item) => ({ ...item }))
}

onMounted(async () => {
  try {
    await Promise.all([
      providersStore.load().catch(() => {}),
      activeLlm.load().catch(() => {}),
    ])
    syncFromStore()
    if (!newCli.value && providersStore.providers.length > 0) {
      newCli.value = providersStore.providers[0].id
    }
  } finally {
    initialLoading.value = false
  }
})

watch(
  () => activeLlm.fallback,
  () => {
    if (!hasUnsavedChanges.value) {
      syncFromStore()
    }
  },
  { deep: true },
)

const providerOptions = computed(() =>
  providersStore.providers.map((provider) => ({
    label: provider.installed ? provider.label : t('providers.notInstalled', { label: provider.label }),
    value: provider.id,
  })),
)

const hasUnsavedChanges = computed(() => {
  const current = JSON.stringify({
    enabled: enabled.value,
    cooldownSecs: Math.max(0, Number(cooldownSecs.value) || 0),
    chain: chain.value,
  })
  const saved = JSON.stringify({
    enabled: activeLlm.fallback.enabled,
    cooldownSecs: activeLlm.fallback.cooldownSecs,
    chain: activeLlm.fallback.chain,
  })
  return current !== saved
})

function providerOf(cli: string) {
  return providersStore.providers.find((p) => p.id === cli)
}

function providerLabel(cli: string): string {
  return providerOf(cli)?.label ?? (cli || t('providers.fallback.undefined'))
}

function isProviderInstalled(cli: string): boolean {
  return providerOf(cli)?.installed ?? false
}

function modelsForCli(cli: string): string[] {
  const provider = providerOf(cli)
  if (!provider) return []
  const list = [...provider.models]
  if (provider.defaultModel && !list.includes(provider.defaultModel)) {
    list.unshift(provider.defaultModel)
  }
  return list
}

function modelOptionsFor(cli: string): { label: string; value: string }[] {
  return modelsForCli(cli).map((model) => ({ label: model, value: model }))
}

function targetModeOf(item: FallbackChainItem): TargetMode {
  return item.model ? 'model' : 'tier'
}

function describeTarget(item: Pick<FallbackChainItem, 'cli' | 'modelTier' | 'model' | 'reasoningEffort'>): string {
  const parts: string[] = []
  if (item.model) {
    parts.push(item.model)
  } else if (item.modelTier) {
    parts.push(t('providers.fallback.tierDescription', { tier: TIER_LABELS.value[item.modelTier] }))
  } else {
    parts.push(t('providers.fallback.defaultModel'))
  }
  const effort = normalizeReasoningEffort(item.reasoningEffort)
  if (effort) {
    parts.push(t('providers.fallback.reasoningDescription', { effort: EFFORT_LABELS[effort] }))
  }
  return parts.join(' · ')
}

function stepWarning(item: FallbackChainItem, index: number): string | null {
  if (!isProviderInstalled(item.cli)) {
    return t('providers.fallback.warnNotInstalled')
  }
  if (
    activeLlm.active.cli === item.cli &&
    (activeLlm.active.model ?? null) === (item.model ?? null) &&
    (activeLlm.active.modelTier ?? null) === (item.modelTier ?? null)
  ) {
    return t('providers.fallback.warnRepeatsPrimary')
  }
  const duplicateIndex = chain.value.findIndex(
    (other, idx) =>
      idx !== index &&
      other.cli === item.cli &&
      (other.model ?? null) === (item.model ?? null) &&
      (other.modelTier ?? null) === (item.modelTier ?? null),
  )
  if (duplicateIndex !== -1 && duplicateIndex < index) {
    return t('providers.fallback.warnDuplicatesStep', { step: duplicateIndex + 1 })
  }
  return null
}

function updateStepCli(index: number, cli: string): void {
  const next = [...chain.value]
  const current = next[index]
  if (!current) return
  const models = modelsForCli(cli)
  next[index] = {
    ...current,
    cli,
    model: current.model ? models[0] ?? null : null,
    modelTier: current.model ? null : current.modelTier ?? 'intermediate',
  }
  chain.value = next
}

function updateStepMode(index: number, mode: TargetMode): void {
  const next = [...chain.value]
  const current = next[index]
  if (!current) return
  const models = modelsForCli(current.cli)
  next[index] =
    mode === 'model'
      ? { ...current, model: current.model ?? models[0] ?? providerOf(current.cli)?.defaultModel ?? '', modelTier: null }
      : { ...current, model: null, modelTier: current.modelTier ?? 'intermediate' }
  chain.value = next
}

function updateStepTier(index: number, tier: ModelTier): void {
  const next = [...chain.value]
  const current = next[index]
  if (!current) return
  next[index] = { ...current, modelTier: tier, model: null }
  chain.value = next
}

function updateStepModel(index: number, model: string): void {
  const next = [...chain.value]
  const current = next[index]
  if (!current) return
  next[index] = { ...current, model: model.trim() || null, modelTier: null }
  chain.value = next
}

function updateStepEffort(index: number, effort: string): void {
  const next = [...chain.value]
  const current = next[index]
  if (!current) return
  next[index] = { ...current, reasoningEffort: (effort || null) as ReasoningEffort | null }
  chain.value = next
}

function moveStep(from: number, to: number): void {
  if (from === to || from < 0 || to < 0 || from >= chain.value.length || to >= chain.value.length) return
  const next = [...chain.value]
  const [item] = next.splice(from, 1)
  next.splice(to, 0, item)
  chain.value = next
  if (expandedIndex.value === from) {
    expandedIndex.value = to
  } else if (expandedIndex.value === to) {
    expandedIndex.value = from
  }
}

function removeStep(index: number): void {
  chain.value = chain.value.filter((_, idx) => idx !== index)
  if (expandedIndex.value === index) {
    expandedIndex.value = null
  } else if (expandedIndex.value !== null && expandedIndex.value > index) {
    expandedIndex.value -= 1
  }
}

function addStep(): void {
  if (!newCli.value) return
  const effort = (newEffort.value || null) as ReasoningEffort | null
  const models = modelsForCli(newCli.value)
  const item: FallbackChainItem =
    newMode.value === 'model'
      ? {
          cli: newCli.value,
          model: newModel.value.trim() || models[0] || providerOf(newCli.value)?.defaultModel || null,
          modelTier: null,
          reasoningEffort: effort,
        }
      : {
          cli: newCli.value,
          modelTier: newTier.value,
          model: null,
          reasoningEffort: effort,
        }
  chain.value = [...chain.value, item]
  expandedIndex.value = chain.value.length - 1
  feedbackMsg.value = null
  feedbackError.value = null
}

function onNewCliChange(cli: string | undefined): void {
  const next = cli ?? ''
  newCli.value = next
  if (newMode.value === 'model') {
    newModel.value = modelsForCli(next)[0] ?? ''
  }
}

function onNewModeChange(mode: TargetMode): void {
  newMode.value = mode
  if (mode === 'model' && !newModel.value) {
    newModel.value = modelsForCli(newCli.value)[0] ?? ''
  }
}

function onDragStart(index: number): void {
  dragFromIndex.value = index
}

function onDragOver(event: DragEvent, index: number): void {
  event.preventDefault()
  dragOverIndex.value = index
}

function onDrop(index: number): void {
  if (dragFromIndex.value !== null && dragFromIndex.value !== index) {
    moveStep(dragFromIndex.value, index)
  }
  dragFromIndex.value = null
  dragOverIndex.value = null
}

function onDragEnd(): void {
  dragFromIndex.value = null
  dragOverIndex.value = null
}

function discardChanges(): void {
  syncFromStore()
  expandedIndex.value = null
  feedbackMsg.value = null
  feedbackError.value = null
}

async function saveConfig(): Promise<void> {
  saving.value = true
  feedbackMsg.value = null
  feedbackError.value = null
  try {
    await activeLlm.saveFallback({
      enabled: enabled.value,
      cooldownSecs: Math.max(0, Number(cooldownSecs.value) || 0),
      chain: chain.value,
    })
    feedbackMsg.value = t('providers.fallback.saved')
  } catch (error) {
    feedbackError.value = t('providers.fallback.saveError', { error: String(error) })
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div v-if="initialLoading" class="flex flex-col gap-4">
    <section :class="PANEL_CLASSES">
      <UiSkeleton type="heading, subtitle, list-item, card" />
    </section>
    <section :class="PANEL_CLASSES">
      <UiSkeleton type="heading, text" />
    </section>
  </div>
  <div v-else class="flex flex-col gap-4">
    <section data-testid="fallback-chain-editor" :aria-label="t('settings.sectionNames.fallback')" :class="PANEL_CLASSES">
      <div class="flex flex-wrap items-start justify-between gap-3 border-b border-line pb-4">
        <div class="flex flex-col gap-1">
          <div class="flex items-center gap-2">
            <h3 class="text-control font-semibold text-ink">{{ t('providers.fallback.title') }}</h3>
            <span
              class="rounded-sm px-2 py-0.5 text-tiny font-semibold"
              :class="enabled ? 'bg-ok-soft text-ok' : 'bg-surface-2 text-muted'"
            >
              {{ enabled ? t('providers.fallback.statusActive', { count: chain.length }, chain.length) : t('providers.fallback.statusDisabled') }}
            </span>
          </div>
          <p class="text-caption text-muted">
            {{ t('providers.fallback.description') }}
          </p>
        </div>
        <UiSwitch v-model="enabled" :label="t('providers.fallback.enableLabel')" />
      </div>

      <!-- Cooldown -->
      <div class="flex flex-wrap items-center justify-between gap-3" :class="!enabled && 'opacity-50 pointer-events-none'">
        <div class="flex flex-col gap-0.5">
          <span class="text-label font-medium text-ink">{{ t('providers.fallback.cooldownTitle') }}</span>
          <span class="text-small text-muted">{{ t('providers.fallback.cooldownHint') }}</span>
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          <button
            v-for="preset in COOLDOWN_PRESETS"
            :key="preset.secs"
            type="button"
            :class="[CHIP_BASE_CLASSES, cooldownSecs === preset.secs ? CHIP_ACTIVE_CLASSES : CHIP_IDLE_CLASSES]"
            @click="cooldownSecs = preset.secs"
          >
            {{ preset.label }}
          </button>
          <label class="ml-1 flex items-center gap-1.5 text-small text-muted">
            <input
              v-model.number="cooldownSecs"
              type="number"
              min="0"
              :aria-label="t('providers.fallback.cooldownAria')"
              class="w-20"
              :class="INPUT_CLASSES"
            />
            <span>s</span>
          </label>
        </div>
      </div>

      <!-- Priority Stack: Principal -> Passos -->
      <div class="flex flex-col gap-2" :class="!enabled && 'opacity-55'">
        <div :class="CARD_CLASSES" class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2.5">
            <span class="grid h-6 min-w-14 place-items-center rounded-sm bg-accent-soft px-2 text-tiny font-semibold text-accent">
              {{ t('providers.fallback.primaryBadge') }}
            </span>
            <span
              class="size-2 shrink-0 rounded-full"
              :class="isProviderInstalled(activeLlm.active.cli) ? 'bg-ok' : 'bg-warn'"
              aria-hidden="true"
            />
            <div class="flex flex-col">
              <span class="text-control font-semibold text-ink">{{ providerLabel(activeLlm.active.cli) }}</span>
              <span class="text-small text-muted">{{ describeTarget(activeLlm.active) }}</span>
            </div>
          </div>
          <UiButton variant="quiet" size="sm" @press="providersStore.openSetup()">
            {{ t('providers.fallback.changePrimary') }}
          </UiButton>
        </div>

        <div class="flex items-center gap-2 pl-4 text-tiny text-muted">
          <span class="h-4 w-px bg-line" aria-hidden="true" />
          <span>{{ t('providers.fallback.cooldownArrow', { secs: cooldownSecs }) }}</span>
        </div>

        <ul v-if="chain.length > 0" class="flex flex-col gap-2">
          <li
            v-for="(item, index) in chain"
            :key="`${item.cli}-${index}`"
            draggable="true"
            :class="[
              STEP_CARD_CLASSES,
              dragOverIndex === index ? 'border-accent bg-accent-soft/30' : undefined,
            ]"
            @dragstart="onDragStart(index)"
            @dragover="onDragOver($event, index)"
            @drop="onDrop(index)"
            @dragend="onDragEnd"
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex min-w-0 items-center gap-2.5">
                <span
                  class="cursor-grab text-muted select-none active:cursor-grabbing"
                  :title="t('providers.fallback.dragToReorder')"
                  aria-hidden="true"
                >
                  ⋮⋮
                </span>
                <span class="grid size-6 shrink-0 place-items-center rounded-sm bg-surface-2 font-mono text-tiny font-semibold text-ink">
                  {{ index + 1 }}
                </span>
                <span
                  class="size-2 shrink-0 rounded-full"
                  :class="isProviderInstalled(item.cli) ? 'bg-ok' : 'bg-warn'"
                  aria-hidden="true"
                />
                <div class="flex min-w-0 flex-col">
                  <span class="truncate text-control font-medium text-ink">{{ providerLabel(item.cli) }}</span>
                  <span class="truncate text-small text-muted">{{ describeTarget(item) }}</span>
                </div>
              </div>

              <div class="flex items-center gap-1">
                <UiButton
                  variant="quiet"
                  size="sm"
                  :disabled="index === 0"
                  :aria-label="t('providers.fallback.moveUp')"
                  @press="moveStep(index, index - 1)"
                >
                  ↑
                </UiButton>
                <UiButton
                  variant="quiet"
                  size="sm"
                  :disabled="index === chain.length - 1"
                  :aria-label="t('providers.fallback.moveDown')"
                  @press="moveStep(index, index + 1)"
                >
                  ↓
                </UiButton>
                <UiEditButton
                  :label="expandedIndex === index ? t('providers.fallback.closeEdit') : t('common.edit')"
                  @press="expandedIndex = expandedIndex === index ? null : index"
                />
                <UiDeleteButton
                  :label="t('providers.remove')"
                  :confirm-title="t('providers.fallback.removeTitle')"
                  :confirm-message="t('providers.fallback.removeMessage', { cli: item.cli })"
                  :confirm-label="t('providers.remove')"
                  @press="removeStep(index)"
                />
              </div>
            </div>

            <p v-if="stepWarning(item, index)" class="mt-1.5 text-tiny font-medium text-warn-text">
              {{ stepWarning(item, index) }}
            </p>

            <!-- Edição inline do passo -->
            <div
              v-if="expandedIndex === index"
              class="mt-3 grid grid-cols-1 gap-2.5 border-t border-line pt-3 sm:grid-cols-2 lg:grid-cols-4"
            >
              <label class="flex flex-col gap-1 text-small text-muted">
                <span>{{ t('providers.fallback.providerLabel') }}</span>
                <UiSelect
                  :model-value="item.cli"
                  :options="providerOptions"
                  :label="t('providers.fallback.providerLabel')"
                  @update:model-value="updateStepCli(index, $event ?? '')"
                />
              </label>

              <label class="flex flex-col gap-1 text-small text-muted">
                <span>{{ t('providers.fallback.selectionLabel') }}</span>
                <UiSelect
                  :model-value="targetModeOf(item)"
                  :options="MODE_OPTIONS"
                  :label="t('providers.fallback.selectionLabel')"
                  @update:model-value="updateStepMode(index, $event as TargetMode)"
                />
              </label>

              <label v-if="targetModeOf(item) === 'tier'" class="flex flex-col gap-1 text-small text-muted">
                <span>{{ t('providers.fallback.tierFieldLabel') }}</span>
                <UiSelect
                  :model-value="item.modelTier ?? 'intermediate'"
                  :options="TIER_OPTIONS"
                  :label="t('providers.fallback.tierFieldLabel')"
                  @update:model-value="updateStepTier(index, $event as ModelTier)"
                />
              </label>

              <label v-else class="flex flex-col gap-1 text-small text-muted">
                <span>{{ t('providers.fallback.modelLabel') }}</span>
                <UiSelect
                  v-if="modelOptionsFor(item.cli).length > 0"
                  :model-value="item.model ?? ''"
                  :options="modelOptionsFor(item.cli)"
                  :label="t('providers.fallback.modelLabel')"
                  @update:model-value="updateStepModel(index, $event ?? '')"
                />
                <input
                  v-else
                  :value="item.model ?? ''"
                  type="text"
                  :placeholder="t('providers.fallback.modelIdPlaceholder')"
                  :class="INPUT_CLASSES"
                  @input="updateStepModel(index, ($event.target as HTMLInputElement).value)"
                />
              </label>

              <label class="flex flex-col gap-1 text-small text-muted">
                <span>{{ t('providers.fallback.reasoningLabel') }}</span>
                <UiSelect
                  :model-value="item.reasoningEffort ?? ''"
                  :options="EFFORT_SELECT_OPTIONS"
                  :label="t('providers.fallback.reasoningLabel')"
                  @update:model-value="updateStepEffort(index, $event ?? '')"
                />
              </label>
            </div>
          </li>
        </ul>
        <div v-else class="rounded-md border border-dashed border-line px-4 py-5 text-center text-caption text-muted">
          {{ t('providers.fallback.emptyChain') }}
        </div>
      </div>

      <!-- Construtor rápido -->
      <div
        data-testid="fallback-add-row"
        class="flex flex-wrap items-end gap-2 rounded-md border border-line bg-surface-2/40 p-3"
      >
        <label class="flex flex-col gap-1 text-small text-muted">
          <span>{{ t('providers.fallback.providerLabel') }}</span>
          <UiSelect :model-value="newCli" :options="providerOptions" :label="t('providers.fallback.providerFallbackLabel')" @update:model-value="onNewCliChange" />
        </label>
        <label class="flex flex-col gap-1 text-small text-muted">
          <span>{{ t('providers.fallback.modeLabel') }}</span>
          <UiSelect
            :model-value="newMode"
            :options="MODE_OPTIONS"
            :label="t('providers.fallback.selectionModeLabel')"
            @update:model-value="onNewModeChange($event as TargetMode)"
          />
        </label>
        <label v-if="newMode === 'tier'" class="flex flex-col gap-1 text-small text-muted">
          <span>{{ t('providers.fallback.tierFieldLabel') }}</span>
          <UiSelect v-model="newTier" :options="TIER_OPTIONS" :label="t('providers.fallback.tierFallbackLabel')" />
        </label>
        <label v-else class="flex flex-col gap-1 text-small text-muted">
          <span>{{ t('providers.fallback.modelLabel') }}</span>
          <UiSelect
            v-if="modelOptionsFor(newCli).length > 0"
            v-model="newModel"
            :options="modelOptionsFor(newCli)"
            :label="t('providers.fallback.modelFallbackLabel')"
          />
          <input
            v-else
            v-model="newModel"
            type="text"
            :placeholder="t('providers.fallback.modelIdPlaceholder')"
            :class="INPUT_CLASSES"
          />
        </label>
        <label class="flex flex-col gap-1 text-small text-muted">
          <span>{{ t('providers.fallback.reasoningLabel') }}</span>
          <UiSelect v-model="newEffort" :options="EFFORT_SELECT_OPTIONS" :label="t('providers.fallback.reasoningLabel')" />
        </label>
        <UiButton variant="quiet" size="sm" :disabled="!newCli" @press="addStep()">
          {{ t('providers.fallback.addStep') }}
        </UiButton>
      </div>

      <!-- Preview da rota + Ações de salvamento -->
      <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3">
        <div class="flex min-w-0 flex-wrap items-center gap-1.5 text-small text-muted">
          <span class="font-medium text-ink">{{ t('providers.fallback.routeLabel') }}</span>
          <span>{{ providerLabel(activeLlm.active.cli) }}</span>
          <template v-for="(item, idx) in chain" :key="`route-${idx}`">
            <span aria-hidden="true">→</span>
            <span>{{ providerLabel(item.cli) }}</span>
          </template>
        </div>

        <div class="flex items-center gap-2">
          <span v-if="hasUnsavedChanges" class="text-small font-medium text-warn-text">
            {{ t('providers.fallback.unsavedChanges') }}
          </span>
          <UiButton
            v-if="hasUnsavedChanges"
            variant="quiet"
            size="sm"
            :disabled="saving"
            @press="discardChanges()"
          >
            {{ t('providers.fallback.discard') }}
          </UiButton>
          <UiButton
            variant="primary"
            size="sm"
            :disabled="saving || !hasUnsavedChanges"
            @press="saveConfig()"
          >
            {{ saving ? t('common.saving') : t('providers.fallback.saveChain') }}
          </UiButton>
        </div>
      </div>

      <p v-if="feedbackMsg" class="text-small text-ok">{{ feedbackMsg }}</p>
      <p v-if="feedbackError" role="alert" class="text-small text-danger">{{ feedbackError }}</p>
    </section>

    <!-- Desvios temporários ativos -->
    <section
      :aria-label="t('providers.fallback.overridesTitle')"
      class="flex flex-col gap-3 rounded-md border border-line bg-surface p-5"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 class="text-control font-semibold text-ink">{{ t('providers.fallback.overridesTitle') }}</h3>
          <p class="text-caption text-muted">
            {{ t('providers.fallback.overridesDesc') }}
          </p>
        </div>
        <UiButton
          v-if="activeLlm.overrides.length > 0"
          variant="quiet"
          size="sm"
          @press="activeLlm.clearAllOverrides()"
        >
          {{ t('providers.fallback.restoreAll') }}
        </UiButton>
      </div>

      <ul v-if="activeLlm.overrides.length > 0" class="flex flex-col divide-y divide-line rounded-md border border-line">
        <li
          v-for="ov in activeLlm.overrides"
          :key="ov.agent"
          class="flex flex-wrap items-center justify-between gap-2 px-3 py-2.5 text-caption"
        >
          <div class="flex flex-col gap-0.5">
            <div class="flex items-center gap-2">
              <span class="font-semibold text-ink">{{ ov.agent }}</span>
              <span class="rounded-sm bg-warn-soft px-1.5 py-0.5 text-tiny font-medium text-warn-text">
                {{ REASON_LABELS[ov.reason] }}
              </span>
            </div>
            <span class="text-small text-muted">
              {{ providerLabel(ov.originalCli) }} ({{ ov.originalModel }}) → {{ providerLabel(ov.cli) }} ({{ ov.model }})
            </span>
          </div>
          <UiButton variant="quiet" size="sm" @press="activeLlm.clearOverride(ov.agent)">
            {{ t('providers.restore') }}
          </UiButton>
        </li>
      </ul>
      <p v-else class="text-caption text-muted">{{ t('providers.fallback.noOverrides') }}</p>
    </section>
  </div>
</template>
