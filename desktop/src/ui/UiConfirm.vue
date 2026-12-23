<script setup lang="ts">
import { ref } from 'vue'
import UiButton from './UiButton.vue'
import UiConfirmDialog from './UiConfirmDialog.vue'

defineProps<{
  label: string
  message: string
  confirmLabel: string
  busy?: boolean
}>()
const emit = defineEmits<{ confirm: [] }>()

const ROOT_CLASSES = 'flex min-w-0 flex-wrap items-center gap-2'
const asking = ref(false)

function accept(): void {
  asking.value = false
  emit('confirm')
}
</script>

<template>
  <div :class="ROOT_CLASSES">
    <UiButton variant="danger" size="sm" :disabled="busy" data-testid="confirm-open" @press="asking = true">
      {{ label }}
    </UiButton>
    <UiConfirmDialog
      :open="asking"
      :title="confirmLabel"
      :message="message"
      :confirm-label="confirmLabel"
      :busy="busy"
      cancel-test-id="confirm-cancel"
      confirm-test-id="confirm-accept"
      @close="asking = false"
      @confirm="accept"
    />
  </div>
</template>
