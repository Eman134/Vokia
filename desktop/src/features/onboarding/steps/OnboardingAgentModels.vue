<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCombobox from '../../../ui/UiCombobox.vue'
import type { ProviderWithStatus } from '../../providers/providersApi'
import { useProviders } from '../../providers/useProviders'
import { EFFORT_LABELS } from '../../providers/providerModelCatalog'
import { tierEffortOf } from '../../providers/catalog/tierEffort'
import TierEffortSlider from '../../providers/modelPicker/TierEffortSlider.vue'
import type { ModelTier } from '../../team/teamApi'
import { useOnboardingLlm } from '../useOnboardingLlm'

const TIERS: readonly { id: ModelTier; labelKey: string }[] = [
  { id: 'basic', labelKey: 'providers.tierBasic' },
  { id: 'intermediate', labelKey: 'providers.tierIntermediate' },
  { id: 'advanced', labelKey: 'providers.tierAdvanced' },
]
const FIELD_ROW_CLASSES = 'grid grid-cols-[6rem_minmax(0,1fr)_auto] items-center gap-3'
const LABEL_CLASSES = 'text-label font-medium text-muted'

const props = defineProps<{ provider: ProviderWithStatus }>()

const { t } = useI18n()
const providersStore = useProviders()
const onboardingLlm = useOnboardingLlm()
const editing = ref(false)

const discovering = computed(() => Boolean(providersStore.discovering[props.provider.id]))
const hasModels = computed(() => TIERS.some(({ id }) => onboardingLlm.tierModels[id]))

function tierInputId(tier: ModelTier): string {
  return `onboarding-model-${tier}`
}

function effortLabel(tier: ModelTier): string {
  const effort = tierEffortOf(props.provider, { model: onboardingLlm.tierModels[tier], effort: onboardingLlm.tierEfforts[tier] })
  return effort ? ` · ${EFFORT_LABELS[effort]}` : ''
}

function refreshModels(): void {
  // A falha fica no store; sem modelos, a tela oferece tentar de novo.
  void providersStore.discover(props.provider.id).catch(() => undefined)
}

watch(
  // Uma fonte por valor: reler os provedores sem mudar os níveis não pode descartar o que a pessoa editou.
  [() => props.provider.id, () => props.provider.defaultModel, ...TIERS.flatMap(({ id }) => [() => props.provider.tiers[id], () => props.provider.tierEfforts?.[id]])],
  () => {
    const { tiers, tierEfforts, defaultModel } = props.provider
    onboardingLlm.tierModels = {
      basic: tiers.basic || defaultModel,
      intermediate: tiers.intermediate || defaultModel,
      advanced: tiers.advanced || defaultModel,
    }
    onboardingLlm.tierEfforts = {
      basic: tierEfforts?.basic ?? null,
      intermediate: tierEfforts?.intermediate ?? null,
      advanced: tierEfforts?.advanced ?? null,
    }
  },
  { immediate: true },
)

watch(
  () => props.provider.id,
  () => {
    editing.value = false
    if (props.provider.installed && props.provider.models.length === 0 && !discovering.value) refreshModels()
  },
  { immediate: true },
)
</script>

<template>
  <section data-testid="onboarding-agent-models" class="flex flex-col gap-3">
    <div class="flex items-center justify-between gap-3">
      <h2 class="text-control font-semibold text-ink">{{ t('onboarding.providers.modelsTitle', { provider: provider.label }) }}</h2>
      <UiButton v-if="hasModels" variant="quiet" size="sm" data-testid="onboarding-edit-models" @press="editing = !editing">
        {{ editing ? t('onboarding.providers.doneModels') : t('onboarding.providers.adjustModels') }}
      </UiButton>
    </div>

    <div v-if="editing" class="flex flex-col gap-2">
      <div v-for="tier in TIERS" :key="tier.id" :class="FIELD_ROW_CLASSES">
        <label :for="tierInputId(tier.id)" :class="LABEL_CLASSES">{{ t(tier.labelKey) }}</label>
        <UiCombobox :id="tierInputId(tier.id)" v-model="onboardingLlm.tierModels[tier.id]" :data-tier="tier.id" :options="provider.models" :loading="discovering" />
        <TierEffortSlider
          v-model:model="onboardingLlm.tierModels[tier.id]"
          v-model:effort="onboardingLlm.tierEfforts[tier.id]"
          :provider="provider"
          :tier-label="t(tier.labelKey)"
          :data-tier-effort="tier.id"
        />
      </div>
    </div>
    <dl v-else-if="hasModels" class="grid grid-cols-3 gap-3 rounded-md bg-surface-2 px-3 py-2.5">
      <div v-for="tier in TIERS" :key="tier.id" class="flex min-w-0 flex-col gap-0.5">
        <dt class="truncate text-small text-muted">{{ t(tier.labelKey) }}{{ effortLabel(tier.id) }}</dt>
        <dd class="truncate font-mono text-small text-ink" :title="onboardingLlm.tierModels[tier.id]">{{ onboardingLlm.tierModels[tier.id] }}</dd>
      </div>
    </dl>
    <div v-else class="flex items-center justify-between gap-3 rounded-md bg-surface-2 px-3 py-2" role="status">
      <span class="text-small text-muted">{{ discovering ? t('onboarding.providers.loadingModels') : t('onboarding.providers.noModels') }}</span>
      <UiButton v-if="!discovering" variant="quiet" size="sm" :disabled="!provider.installed" @press="refreshModels()">{{ t('providers.refresh') }}</UiButton>
    </div>
  </section>
</template>
