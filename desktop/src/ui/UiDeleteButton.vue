<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from './handDrawn'
import UiButton from './UiButton.vue'
import UiCloseButton from './UiCloseButton.vue'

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
    :class="`inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-danger disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`"
    v-bind="$attrs"
    @click="onClick"
  >
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14" />
    </svg>
  </button>

  <Teleport to="body">
    <div
      v-if="confirming"
      class="fixed inset-0 z-60 flex items-center justify-center bg-paper/75 p-4 backdrop-blur-[1px]"
      @mousedown.self="confirming = false"
      @keydown.esc.window="confirming = false"
    >
      <div role="dialog" aria-modal="true" class="flex w-full max-w-sm flex-col gap-4 rounded-lg border border-line bg-surface p-5 shadow-paper">
        <div class="flex items-start justify-between gap-2">
          <h3 class="text-control font-bold text-ink">{{ confirmTitle ?? resolvedLabel }}</h3>
          <UiCloseButton @press="confirming = false" />
        </div>
        <p class="text-caption text-muted">{{ confirmMessage }}</p>
        <div class="flex justify-end gap-2">
          <UiButton variant="quiet" size="sm" @press="confirming = false">{{ t('common.cancel') }}</UiButton>
          <UiButton variant="danger" size="sm" @press="confirm">{{ resolvedConfirmLabel }}</UiButton>
        </div>
      </div>
    </div>
  </Teleport>
</template>
