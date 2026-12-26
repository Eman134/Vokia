<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import { diagnosticStateOf } from '../../providers/card/providerCardStatus'
import { useProviders } from '../../providers/useProviders'
import { useOnboardingLlm } from '../useOnboardingLlm'
import OnboardingAgentModels from './OnboardingAgentModels.vue'
import OnboardingProviderRow from './OnboardingProviderRow.vue'
import StepHeading from './StepHeading.vue'

const { t } = useI18n()

const providersStore = useProviders()
const onboardingLlm = useOnboardingLlm()
const rechecking = ref(false)

const connectedProviders = computed(() =>
  providersStore.providers.filter((provider) => provider.enabled !== false && diagnosticStateOf(provider) === 'connected'),
)
const selectedProvider = computed(
  () => providersStore.providers.find((provider) => provider.id === onboardingLlm.defaultCli) ?? null,
)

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

onMounted(async () => {
  try {
    await providersStore.load()
    await recheckConnections()
  } catch {
    // erro já registrado em providersStore.error
  }
  await onboardingLlm.initFromSettings(connectedProviders.value.map((provider) => provider.id))
})

watch(connectedProviders, (list) => {
  if (!onboardingLlm.defaultCli && list.length > 0) onboardingLlm.defaultCli = list[0].id
})
</script>

<template>
  <div data-testid="onboarding-providers-step" class="flex w-full flex-col gap-5">
    <StepHeading :title="t('onboarding.providers.title')" :text="t('onboarding.providers.text')" />

    <UiNotice
      v-if="!providersStore.loading && connectedProviders.length === 0"
      :text="t('onboarding.providers.noneConnectedNotice')"
    />

    <div class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between gap-2">
        <span class="text-label font-medium text-muted">
          {{ t('onboarding.providers.connectedCount', { connected: connectedProviders.length, total: providersStore.providers.length }) }}
        </span>
        <div class="flex items-center gap-1">
          <UiButton
            data-testid="onboarding-recheck-connections"
            variant="quiet"
            size="sm"
            :disabled="rechecking || providersStore.loading"
            @press="recheckConnections()"
          >
            {{ rechecking ? t('onboarding.providers.checking') : t('onboarding.providers.recheck') }}
          </UiButton>
          <UiButton data-testid="onboarding-open-setup" variant="quiet" size="sm" @press="providersStore.openAddProvider()">
            {{ t('onboarding.providers.addCustom') }}
          </UiButton>
        </div>
      </div>

      <ul role="radiogroup" :aria-label="t('onboarding.providers.preferredProvider')" class="flex flex-col divide-y divide-line rounded-md border border-line">
        <OnboardingProviderRow
          v-for="provider in providersStore.providers"
          :key="provider.id"
          :provider="provider"
          :selected="onboardingLlm.defaultCli === provider.id"
          @select="(id) => (onboardingLlm.defaultCli = id)"
        />
      </ul>
    </div>

    <OnboardingAgentModels v-if="selectedProvider" :provider="selectedProvider" />
  </div>
</template>
