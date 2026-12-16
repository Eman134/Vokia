<script setup lang="ts">
import { Trash2 } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_DANGER_CLASSES } from './handDrawn'
import UiButton from './UiButton.vue'
import UiCloseButton from './UiCloseButton.vue'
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

  <Teleport to="body">
    <div
      v-if="confirming"
      class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
      @mousedown.self="confirming = false"
      @keydown.esc.window="confirming = false"
    >
      <div role="dialog" aria-modal="true" class="flex w-full max-w-sm flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper">
        <div class="flex items-start justify-between gap-2">
          <h3 class="text-balance text-control font-bold text-ink">{{ confirmTitle ?? resolvedLabel }}</h3>
          <UiCloseButton @press="confirming = false" />
        </div>
        <p class="text-pretty text-caption text-muted">{{ confirmMessage }}</p>
        <div class="flex justify-end gap-2">
          <UiButton variant="quiet" size="sm" @press="confirming = false">{{ t('common.cancel') }}</UiButton>
          <UiButton variant="danger" size="sm" @press="confirm">{{ resolvedConfirmLabel }}</UiButton>
        </div>
      </div>
    </div>
  </Teleport>
</template>
