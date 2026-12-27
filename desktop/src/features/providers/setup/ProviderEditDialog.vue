<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import UiCombobox from '../../../ui/UiCombobox.vue'
import UiField from '../../../ui/UiField.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import type { ModelTier, ReasoningEffort } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'
import { resolvedTierEfforts } from '../catalog/tierEffort'
import TierEffortSlider from '../modelPicker/TierEffortSlider.vue'
import type { ProviderWithStatus, TestProviderResult } from '../providersApi'
import { useProviders } from '../useProviders'
import { applyTiersToAgents } from './applyTiersToAgents'
import { changedTiers, cloneConfig, effectiveTransport, isolatedArgsText, MODEL_TIERS, setIsolatedArgs, testModelOf } from './providerConfigDraft'
import SetupDialogShell from './SetupDialogShell.vue'
import TestResultLine from './TestResultLine.vue'

const TIER_TEXT: Record<ModelTier, { label: string; placeholder: string }> = {
  basic: { label: 'providers.tierBasic', placeholder: 'providers.setup.basicPlaceholder' },
  intermediate: { label: 'providers.tierIntermediate', placeholder: 'providers.setup.intermediatePlaceholder' },
  advanced: { label: 'providers.tierAdvanced', placeholder: 'providers.setup.advancedPlaceholder' },
}
// Só a primeira faixa mostra o botão de atualizar a lista de modelos: as três usam a mesma lista.
const REFRESH_TIER: ModelTier = 'basic'

const props = defineProps<{ provider: ProviderWithStatus }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const providers = useProviders()
const roster = useRoster()
const draft = ref({ ...cloneConfig(props.provider), toolTransport: effectiveTransport(props.provider) })
const originalTiers = { ...draft.value.tiers }
const isolatedArgs = ref(isolatedArgsText(props.provider))
const pendingTiers = ref<ModelTier[] | null>(null)
const discoverWarning = ref<string | null>(null)
const testResult = ref<TestProviderResult | null>(null)
const testing = ref(false)
const saving = ref(false)
const error = ref<string | null>(null)
const pendingTierLabels = computed(() => (pendingTiers.value ?? []).map((tier) => t(TIER_TEXT[tier].label)).join(', '))

function tierInputId(tier: ModelTier): string {
  return `provider-edit-${tier}`
}

function close(): void {
  if (!saving.value) emit('close')
}

function setTierEffort(tier: ModelTier, effort: ReasoningEffort | null): void {
  draft.value.tierEfforts = { ...draft.value.tierEfforts, [tier]: effort ?? undefined }
}

async function refreshModels(): Promise<void> {
  discoverWarning.value = null
  try {
    const result = await providers.discover(draft.value.id)
    draft.value.models = [...result.models]
    discoverWarning.value = result.warning ?? null
  } catch (cause) {
    error.value = String(cause)
  }
}

async function test(): Promise<void> {
  testing.value = true
  testResult.value = null
  try {
    testResult.value = await providers.testConfig(draft.value, testModelOf(draft.value))
  } catch (cause) {
    error.value = String(cause)
  } finally {
    testing.value = false
  }
}

async function commit(applyToAgents: boolean): Promise<void> {
  const changed = pendingTiers.value ?? []
  pendingTiers.value = null
  if (draft.value.protocol === 'generic-cli') setIsolatedArgs(draft.value, isolatedArgs.value)
  saving.value = true
  error.value = null
  try {
    await providers.save({ ...draft.value, tierEfforts: resolvedTierEfforts(draft.value) })
    if (applyToAgents) await applyTiersToAgents(roster, draft.value, changed)
    emit('close')
  } catch (cause) {
    error.value = String(cause)
  } finally {
    saving.value = false
  }
}

// Faixa trocada com agentes no elenco pergunta antes se eles devem seguir o novo modelo.
function save(): void {
  const changed = changedTiers(draft.value, originalTiers)
  if (changed.length > 0 && roster.agents.length > 0) pendingTiers.value = changed
  else void commit(false)
}
</script>

<template>
  <SetupDialogShell :title="t('providers.setup.editTitle', { label: draft.label })" size-classes="max-h-[85vh] w-130 overflow-y-auto" testid="provider-edit-dialog" @close="close">
    <template #subtitle><p class="font-mono text-small text-muted">{{ draft.defaultCommand }}</p></template>
    <template #actions><UiCloseButton @press="close()" /></template>

    <div class="flex flex-col gap-3">
      <div v-for="tier in MODEL_TIERS" :key="tier" class="flex flex-col gap-1.5">
        <div class="flex min-h-6 items-center justify-between gap-3">
          <label :for="tierInputId(tier)" class="text-label font-medium text-muted">{{ t(TIER_TEXT[tier].label) }}</label>
          <TierEffortSlider
            v-model:model="draft.tiers[tier]"
            :effort="draft.tierEfforts?.[tier] ?? null"
            :provider="draft"
            :tier-label="t(TIER_TEXT[tier].label)"
            :data-tier-effort="tier"
            @update:effort="setTierEffort(tier, $event)"
          />
        </div>
        <UiCombobox
          v-model="draft.tiers[tier]"
          :options="draft.models"
          :loading="tier === REFRESH_TIER && Boolean(providers.discovering[draft.id])"
          :show-refresh="tier === REFRESH_TIER"
          :refresh-label="t('providers.refresh')"
          :placeholder="t(TIER_TEXT[tier].placeholder)"
          :data-tier="tier"
          :id="tierInputId(tier)"
          @refresh="refreshModels()"
        />
      </div>
    </div>
    <UiField
      v-if="draft.protocol === 'generic-cli'"
      v-model="isolatedArgs"
      mono
      :label="t('providers.setup.isolatedArgs')"
      :description="t('providers.setup.isolatedArgsHint')"
      data-testid="provider-isolated-args"
    />
    <p v-if="discoverWarning" class="text-small text-warn-text">{{ discoverWarning }}</p>
    <TestResultLine v-if="testResult" :result="testResult" />
    <UiNotice v-if="error" :text="error" @close="error = null" />

    <div class="flex items-center justify-between gap-2 border-t border-line pt-3">
      <UiButton variant="quiet" size="lg" :disabled="testing" @press="test()">{{ testing ? t('providers.testing') : t('settings.sections.agents.test') }}</UiButton>
      <div class="flex items-center gap-2">
        <UiButton variant="quiet" size="lg" @press="close()">{{ t('common.cancel') }}</UiButton>
        <UiButton data-testid="provider-edit-save" variant="primary" size="lg" :disabled="saving" @press="save()">{{ saving ? t('common.saving') : t('common.save') }}</UiButton>
      </div>
    </div>
  </SetupDialogShell>

  <SetupDialogShell
    v-if="pendingTiers"
    :title="t('providers.setup.applyTiersTitle')"
    size-classes="w-full max-w-md"
    layer-class="z-70"
    testid="provider-apply-tiers-dialog"
    @close="pendingTiers = null"
  >
    <template #actions><UiCloseButton @press="pendingTiers = null" /></template>
    <p class="text-caption leading-relaxed text-muted">{{ t('providers.setup.applyTiersBody', { tiers: pendingTierLabels, label: draft.label }) }}</p>
    <div class="flex flex-wrap justify-end gap-2">
      <UiButton variant="quiet" size="sm" :disabled="saving" @press="commit(false)">{{ t('providers.setup.applyTiersNo') }}</UiButton>
      <UiButton variant="primary" size="sm" :disabled="saving" @press="commit(true)">{{ saving ? t('providers.setup.applying') : t('providers.setup.applyTiersYes') }}</UiButton>
    </div>
  </SetupDialogShell>
</template>
