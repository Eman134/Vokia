<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCombobox from '../../../ui/UiCombobox.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import ProviderConnectionCard from '../../providers/ProviderConnectionCard.vue'
import { useProviders } from '../../providers/useProviders'
import { useOnboardingLlm } from '../useOnboardingLlm'
import StepHeading from './StepHeading.vue'

const { t } = useI18n()

const providersStore = useProviders()
const onboardingLlm = useOnboardingLlm()
const rechecking = ref(false)

async function recheckConnections(): Promise<void> {
  if (rechecking.value) return
  rechecking.value = true
  try {
    await providersStore.checkStatus()
  } catch {
    // erro já registrado em providersStore.error
  } finally {
    rechecking.value = false
  }
}

const connectedProviders = computed(() =>
  providersStore.providers.filter(
    (p) =>
      p.enabled !== false &&
      (p.diagnosticState === 'connected' || p.connectionStatus === 'connected'),
  ),
)

const providerOptions = computed(() => [
  { label: t('onboarding.providers.chooseLater'), value: '' },
  ...providersStore.providers.map((p) => ({
    label: `${p.label}${p.diagnosticState === 'connected' || p.connectionStatus === 'connected' ? '' : p.installed ? t('onboarding.providers.notLoggedInSuffix') : t('onboarding.providers.notInstalledSuffix')}`,
    value: p.id,
  })),
])

const fallbackOptions = computed(() => [
  { label: t('common.none'), value: '' },
  ...providersStore.providers
    .filter((p) => p.id !== onboardingLlm.defaultCli)
    .map((p) => ({ label: p.label, value: p.id })),
])

onMounted(async () => {
  try {
    await providersStore.load()
    await recheckConnections()
  } catch {
    // erro já registrado em providersStore.error
  }
  await onboardingLlm.initFromSettings(connectedProviders.value.map((p) => p.id))
})

watch(
  connectedProviders,
  (list) => {
    if (!onboardingLlm.defaultCli && list.length > 0) {
      onboardingLlm.defaultCli = list[0].id
    }
  },
)

const selectedProvider = computed(
  () => providersStore.providers.find((p) => p.id === onboardingLlm.defaultCli) ?? null,
)
const refreshingModels = ref(false)

watch(
  () => [onboardingLlm.defaultCli, selectedProvider.value?.tiers.basic, selectedProvider.value?.tiers.intermediate, selectedProvider.value?.tiers.advanced],
  () => {
    const p = selectedProvider.value
    if (!p) return
    onboardingLlm.tierModels = {
      basic: p.tiers.basic || p.defaultModel || '',
      intermediate: p.tiers.intermediate || p.defaultModel || '',
      advanced: p.tiers.advanced || p.defaultModel || '',
    }
  },
  { immediate: true },
)

async function refreshSelectedModels(): Promise<void> {
  if (!selectedProvider.value || refreshingModels.value) return
  refreshingModels.value = true
  try {
    await providersStore.discover(selectedProvider.value.id)
  } finally {
    refreshingModels.value = false
  }
}

function selectProvider(id: string): void {
  onboardingLlm.defaultCli = id
}
</script>

<template>
  <div data-testid="onboarding-providers-step" class="flex w-full flex-col gap-6">
    <StepHeading
      :title="t('onboarding.providers.title')"
      :text="t('onboarding.providers.text')"
    />

    <UiNotice
      v-if="!providersStore.loading && connectedProviders.length === 0"
      :text="t('onboarding.providers.noneConnectedNotice')"
    />

    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="text-label font-medium text-muted">
        {{ t('onboarding.providers.connectedCount', { connected: connectedProviders.length, total: providersStore.providers.length }) }}
      </span>
      <div class="flex flex-wrap items-center gap-2">
        <UiButton
          data-testid="onboarding-recheck-connections"
          variant="quiet"
          size="sm"
          :disabled="rechecking || providersStore.loading"
          @press="recheckConnections()"
        >
          {{ rechecking ? t('onboarding.providers.checking') : t('onboarding.providers.recheck') }}
        </UiButton>
        <UiButton
          data-testid="onboarding-open-setup"
          variant="quiet"
          size="sm"
          @press="providersStore.openAddProvider()"
        >
          {{ t('onboarding.providers.addCustom') }}
        </UiButton>
      </div>
    </div>

    <div class="flex flex-col gap-3">
      <ProviderConnectionCard
        v-for="provider in providersStore.providers"
        :key="provider.id"
        :provider="provider"
        selectable
        :selected="onboardingLlm.defaultCli === provider.id"
        @select="selectProvider"
      />
    </div>

    <div class="flex flex-col gap-3.5 rounded-md border border-line bg-surface p-4">
      <span class="text-control font-semibold text-ink">{{ t('onboarding.providers.teamPreference') }}</span>

      <label v-if="providerOptions.length > 0" class="flex flex-col gap-1.5">
        <span class="text-label font-medium text-muted">{{ t('onboarding.providers.preferredProvider') }}</span>
        <UiSelect
          v-model="onboardingLlm.defaultCli"
          data-testid="onboarding-default-provider"
          :options="providerOptions"
          :label="t('onboarding.providers.preferredProvider')"
        />
      </label>

      <div v-if="selectedProvider" class="flex flex-col gap-2.5">
        <span class="text-label font-medium text-muted">{{ t('onboarding.providers.tierModelsTitle') }}</span>
        <div class="grid grid-cols-1 gap-2.5 md:grid-cols-3">
          <div class="flex flex-col gap-1">
            <span class="text-tiny font-medium text-muted">{{ t('providers.tierBasic') }}</span>
            <UiCombobox
              v-model="onboardingLlm.tierModels.basic"
              :options="selectedProvider.models"
              :loading="refreshingModels"
              :show-refresh="false"
            />
          </div>
          <div class="flex flex-col gap-1">
            <span class="text-tiny font-medium text-muted">{{ t('providers.tierIntermediate') }}</span>
            <UiCombobox
              v-model="onboardingLlm.tierModels.intermediate"
              :options="selectedProvider.models"
              :loading="refreshingModels"
              :show-refresh="false"
            />
          </div>
          <div class="flex flex-col gap-1">
            <span class="text-tiny font-medium text-muted">{{ t('providers.tierAdvanced') }}</span>
            <UiCombobox
              v-model="onboardingLlm.tierModels.advanced"
              :options="selectedProvider.models"
              :loading="refreshingModels"
              show-refresh
              @refresh="refreshSelectedModels()"
            />
          </div>
        </div>
      </div>

      <label v-if="providersStore.providers.length >= 2" class="flex flex-col gap-1.5">
        <span class="text-label font-medium text-muted">{{ t('onboarding.providers.fallbackProvider') }}</span>
        <UiSelect
          v-model="onboardingLlm.fallbackCli"
          data-testid="onboarding-fallback-provider"
          :options="fallbackOptions"
          :label="t('onboarding.providers.fallbackProvider')"
        />
      </label>
    </div>
  </div>
</template>
