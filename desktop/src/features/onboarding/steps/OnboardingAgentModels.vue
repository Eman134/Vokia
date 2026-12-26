<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCombobox from '../../../ui/UiCombobox.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import type { ProviderWithStatus } from '../../providers/providersApi'
import { useProviders } from '../../providers/useProviders'
import type { ModelTier } from '../../team/teamApi'
import { useOnboardingLlm } from '../useOnboardingLlm'

const TIERS: readonly { id: ModelTier; labelKey: string }[] = [
  { id: 'basic', labelKey: 'providers.tierBasic' },
  { id: 'intermediate', labelKey: 'providers.tierIntermediate' },
  { id: 'advanced', labelKey: 'providers.tierAdvanced' },
]
const FIELD_ROW_CLASSES = 'grid grid-cols-[7rem_minmax(0,1fr)] items-center gap-3'
const LABEL_CLASSES = 'text-label font-medium text-muted'

const props = defineProps<{ provider: ProviderWithStatus }>()

const { t } = useI18n()
const providersStore = useProviders()
const onboardingLlm = useOnboardingLlm()
const editing = ref(false)

const discovering = computed(() => Boolean(providersStore.discovering[props.provider.id]))
const hasModels = computed(() => TIERS.some(({ id }) => onboardingLlm.tierModels[id]))
const fallbackOptions = computed(() => [
  { label: t('common.none'), value: '' },
  ...providersStore.providers
    .filter((provider) => provider.id !== props.provider.id && provider.enabled !== false && provider.installed)
    .map((provider) => ({ label: provider.label, value: provider.id })),
])

function refreshModels(): void {
  // A falha fica no store; sem modelos, a tela oferece tentar de novo.
  void providersStore.discover(props.provider.id).catch(() => undefined)
}

watch(
  // Uma fonte por valor: reler os provedores sem mudar os níveis não pode descartar o que a pessoa editou.
  [() => props.provider.id, () => props.provider.defaultModel, ...TIERS.map(({ id }) => () => props.provider.tiers[id])],
  () => {
    const { tiers, defaultModel } = props.provider
    onboardingLlm.tierModels = {
      basic: tiers.basic || defaultModel,
      intermediate: tiers.intermediate || defaultModel,
      advanced: tiers.advanced || defaultModel,
    }
  },
  { immediate: true },
)

watch(
  () => props.provider.id,
  (id) => {
    editing.value = false
    if (onboardingLlm.fallbackCli === id) onboardingLlm.fallbackCli = ''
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
      <label v-for="tier in TIERS" :key="tier.id" :class="FIELD_ROW_CLASSES">
        <span :class="LABEL_CLASSES">{{ t(tier.labelKey) }}</span>
        <UiCombobox v-model="onboardingLlm.tierModels[tier.id]" :data-tier="tier.id" :options="provider.models" :loading="discovering" />
      </label>
    </div>
    <dl v-else-if="hasModels" class="grid grid-cols-3 gap-3 rounded-md bg-surface-2 px-3 py-2.5">
      <div v-for="tier in TIERS" :key="tier.id" class="flex min-w-0 flex-col gap-0.5">
        <dt class="text-small text-muted">{{ t(tier.labelKey) }}</dt>
        <dd class="truncate font-mono text-small text-ink" :title="onboardingLlm.tierModels[tier.id]">{{ onboardingLlm.tierModels[tier.id] }}</dd>
      </div>
    </dl>
    <div v-else class="flex items-center justify-between gap-3 rounded-md bg-surface-2 px-3 py-2" role="status">
      <span class="text-small text-muted">{{ discovering ? t('onboarding.providers.loadingModels') : t('onboarding.providers.noModels') }}</span>
      <UiButton v-if="!discovering" variant="quiet" size="sm" :disabled="!provider.installed" @press="refreshModels()">{{ t('providers.refresh') }}</UiButton>
    </div>

    <label v-if="fallbackOptions.length > 1" :class="FIELD_ROW_CLASSES">
      <span :class="LABEL_CLASSES">{{ t('onboarding.providers.fallbackProvider') }}</span>
      <UiSelect
        v-model="onboardingLlm.fallbackCli"
        data-testid="onboarding-fallback-provider"
        :options="fallbackOptions"
        :label="t('onboarding.providers.fallbackProvider')"
      />
    </label>
  </section>
</template>
