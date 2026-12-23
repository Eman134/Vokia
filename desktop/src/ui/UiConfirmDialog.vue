<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from './UiButton.vue'
import UiModal from './UiModal.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    message?: string
    confirmLabel: string
    cancelLabel?: string
    variant?: 'danger' | 'primary'
    busy?: boolean
    testId?: string
    confirmTestId?: string
    cancelTestId?: string
  }>(),
  {
    message: undefined,
    cancelLabel: undefined,
    variant: 'danger',
    busy: false,
    testId: undefined,
    confirmTestId: undefined,
    cancelTestId: undefined,
  },
)

const emit = defineEmits<{
  close: []
  confirm: []
}>()

const { t } = useI18n()
const cancelButton = ref<{ $el: HTMLElement } | null>(null)

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) return
    await nextTick()
    // Cancelar recebe foco inicial: Enter acidental nunca dispara ação destrutiva.
    cancelButton.value?.$el.focus()
  },
)
</script>

<template>
  <UiModal :open="open" :title="title" size="sm" z-index="confirm" :busy="busy" :test-id="testId" @close="emit('close')">
    <slot>
      <p v-if="message" class="text-pretty text-caption text-muted">{{ message }}</p>
    </slot>
    <template #footer>
      <UiButton
        ref="cancelButton"
        variant="quiet"
        size="sm"
        :disabled="busy"
        :data-testid="cancelTestId"
        @press="emit('close')"
      >
        {{ cancelLabel ?? t('common.cancel') }}
      </UiButton>
      <UiButton
        :variant="variant"
        size="sm"
        :disabled="busy"
        :data-testid="confirmTestId"
        @press="emit('confirm')"
      >
        {{ confirmLabel }}
      </UiButton>
    </template>
  </UiModal>
</template>
