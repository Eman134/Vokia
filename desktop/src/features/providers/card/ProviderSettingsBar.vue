<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import type { ProviderWithStatus } from '../providersApi'
import { useProviders } from '../useProviders'

const props = defineProps<{ provider: ProviderWithStatus; enabled: boolean; connected: boolean; envExpanded: boolean }>()
const emit = defineEmits<{ toggleEnv: []; loggedOut: [message: string] }>()
const { t } = useI18n()
const store = useProviders()
const confirming = ref(false)
const loggingOut = ref(false)
const error = ref<string | null>(null)

async function setEnabled(next: boolean): Promise<void> {
  await store.setEnabled(props.provider.id, next, next ? null : t('providers.card.disabledByUser'))
}

async function logout(): Promise<void> {
  loggingOut.value = true
  error.value = null
  try {
    const result = await store.logout(props.provider.id)
    confirming.value = false
    emit('loggedOut', result.message)
  } catch (cause) {
    error.value = String(cause)
  } finally {
    loggingOut.value = false
  }
}
</script>

<template>
  <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-2.5">
    <div class="flex items-center gap-2">
      <UiSwitch :model-value="enabled" :label="t('providers.card.enableProvider', { label: provider.label })" @update:model-value="setEnabled" />
      <span class="text-small text-muted">{{ enabled ? t('providers.card.active') : t('providers.card.disabled') }}</span>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <UiButton :data-testid="`toggle-env-${provider.id}`" variant="quiet" size="sm" :disabled="!enabled" @press="emit('toggleEnv')">
        {{ envExpanded ? t('providers.card.hideEnv') : t('providers.card.env') }}
      </UiButton>
      <UiButton v-if="provider.logout && connected" :data-testid="`logout-provider-${provider.id}`" variant="danger" size="sm" :disabled="!enabled" @press="confirming = true">
        {{ t('providers.card.disconnect') }}
      </UiButton>
    </div>
  </div>

  <div v-if="confirming" class="flex flex-col gap-2 rounded-md border border-line bg-warn-soft p-3 text-small">
    <p class="font-medium text-warn-text">{{ provider.logout?.warning ?? t('providers.card.disconnectConfirm', { label: provider.label }) }}</p>
    <div class="flex justify-end gap-2">
      <UiButton variant="quiet" size="sm" @press="confirming = false">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="danger" size="sm" :disabled="loggingOut" @press="logout">
        {{ loggingOut ? t('providers.card.disconnecting') : t('providers.card.confirmDisconnect') }}
      </UiButton>
    </div>
  </div>
  <p v-if="error" class="text-small text-danger">{{ error }}</p>
</template>
