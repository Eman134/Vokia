<script setup lang="ts">
import { onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import ProviderConnectionCard from './ProviderConnectionCard.vue'
import ProviderQueuePanel from './ProviderQueuePanel.vue'
import { useProviders } from './useProviders'

const { t } = useI18n()
const providersStore = useProviders()

onMounted(() => {
  providersStore.load().catch((error) => {
    console.warn('[settings] falha ao carregar provedores:', error)
  })
})
</script>

<template>
  <div class="flex flex-col gap-4">
    <ProviderQueuePanel />
    <section
      data-testid="settings-providers-panel"
      :aria-label="t('settings.connectedProvidersAria')"
      class="flex flex-col gap-4 rounded-md border border-line bg-surface p-5"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 class="text-control font-semibold text-ink">{{ t('settings.providersAndConnections') }}</h3>
          <p class="text-caption text-muted">
            {{ t('settings.providersAndConnectionsDesc') }}
          </p>
        </div>
        <div class="flex items-center gap-2">
          <UiButton
            variant="quiet"
            size="sm"
            @press="providersStore.checkStatus()"
          >
            {{ t('settings.checkAll') }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            @press="providersStore.openAddProvider()"
          >
            {{ t('settings.addProvider') }}
          </UiButton>
        </div>
      </div>
      <div class="flex flex-col gap-3">
        <ProviderConnectionCard
          v-for="provider in providersStore.providers"
          :key="provider.id"
          :provider="provider"
          show-settings-controls
        />
      </div>
    </section>
  </div>
</template>
