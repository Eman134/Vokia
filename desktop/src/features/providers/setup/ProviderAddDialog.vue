<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import ProviderAdvancedSetup from './ProviderAdvancedSetup.vue'
import ProviderQuickSetup from './ProviderQuickSetup.vue'
import SetupDialogShell from './SetupDialogShell.vue'
import { useProviderAddFlow } from './useProviderAddFlow'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const flow = useProviderAddFlow(props.initial, () => emit('close'))
const mode = ref<'quick' | 'advanced'>('quick')
const cliRunning = ref(false)

function close(): void {
  if (!flow.saving.value) emit('close')
}

function enterAdvanced(): void {
  if (!flow.cliName.value.trim()) flow.cliName.value = flow.cliCommand.value.trim()
  mode.value = 'advanced'
  cliRunning.value = false
}
</script>

<template>
  <!-- Com a CLI rodando, um clique fora a encerraria no meio da configuração. -->
  <SetupDialogShell
    :title="t('providers.setup.addTitle')"
    size-classes="max-w-2xl!"
    testid="provider-add-dialog"
    :close-on-backdrop="!cliRunning"
    @close="close"
  >
    <template #actions>
      <UiCloseButton @press="close()" />
    </template>
    <ProviderQuickSetup v-if="mode === 'quick'" :flow="flow" @advanced="enterAdvanced" @close="close" @running="cliRunning = $event" />
    <ProviderAdvancedSetup v-else :flow="flow" @back="mode = 'quick'" @close="close" />
  </SetupDialogShell>
</template>
