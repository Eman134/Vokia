<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import type { ProviderWithStatus } from '../providersApi'
import { useProviders } from '../useProviders'
import SetupDialogShell from './SetupDialogShell.vue'

const props = defineProps<{ provider: ProviderWithStatus }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const providers = useProviders()
const removing = ref(false)
const error = ref<string | null>(null)

function close(): void {
  if (!removing.value) emit('close')
}

async function confirm(): Promise<void> {
  removing.value = true
  error.value = null
  try {
    await providers.remove(props.provider.id)
    emit('close')
  } catch (cause) {
    error.value = String(cause)
  } finally {
    removing.value = false
  }
}
</script>

<template>
  <SetupDialogShell :title="t('providers.setup.removeTitle', { label: provider.label })" size-classes="w-100" testid="provider-remove-dialog" @close="close">
    <p class="text-caption text-muted">{{ t('providers.setup.removeBody') }}</p>
    <UiNotice v-if="error" :text="error" @close="error = null" />
    <div class="flex justify-end gap-2">
      <UiButton variant="quiet" size="lg" :disabled="removing" @press="close()">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="danger" size="lg" :disabled="removing" @press="confirm()">{{ removing ? t('providers.removing') : t('providers.remove') }}</UiButton>
    </div>
  </SetupDialogShell>
</template>
