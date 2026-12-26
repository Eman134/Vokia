<script setup lang="ts">
import { Trash2 } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_DANGER_CLASSES } from './handDrawn'
import UiConfirmDialog from './UiConfirmDialog.vue'
import UiIcon from './UiIcon.vue'

const { t } = useI18n()

const props = withDefaults(
  defineProps<{
    label?: string
    disabled?: boolean
    confirmTitle?: string
    confirmMessage?: string
    confirmLabel?: string
  }>(),
  {
    label: undefined,
    disabled: false,
    confirmTitle: undefined,
    confirmMessage: undefined,
    confirmLabel: undefined,
  },
)

const resolvedLabel = computed(() => props.label ?? t('common.delete'))
const resolvedConfirmLabel = computed(() => props.confirmLabel ?? t('common.delete'))

const emit = defineEmits<{ press: [] }>()
const confirming = ref(false)

function onClick(): void {
  if (props.confirmMessage) {
    confirming.value = true
    return
  }
  emit('press')
}

function confirm(): void {
  confirming.value = false
  emit('press')
}
</script>

<template>
  <button
    type="button"
    :disabled="disabled"
    :aria-label="resolvedLabel"
    :title="resolvedLabel"
    :class="ICON_BUTTON_DANGER_CLASSES"
    v-bind="$attrs"
    @click="onClick"
  >
    <UiIcon :icon="Trash2" :size="15" />
  </button>

  <UiConfirmDialog
    :open="confirming"
    :title="confirmTitle ?? resolvedLabel"
    :message="confirmMessage"
    :confirm-label="resolvedConfirmLabel"
    @close="confirming = false"
    @confirm="confirm"
  />
</template>
