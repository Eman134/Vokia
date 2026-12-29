<script setup lang="ts">
import { RotateCcw, Terminal, X } from 'lucide-vue-next'
import { nextTick, onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { trapFocus } from '../backlog/dialogFocus'
import { TOOLBAR_BUTTON_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { useRestoreFocus } from '../../ui/useRestoreFocus'

const SECONDARY_ACTION_CLASSES = `${TOOLBAR_BUTTON_CLASSES} h-9 w-full justify-center px-3.5 text-control`

const props = defineProps<{
  busy?: boolean
}>()

const emit = defineEmits<{
  reload: []
  openShell: []
  close: []
  dismiss: []
}>()

const { t } = useI18n()
const titleId = useId()
const dialogRef = ref<HTMLElement>()
useRestoreFocus()

function requestDismiss(): void {
  if (props.busy) return
  emit('dismiss')
}

function onBackdropMouseDown(event: MouseEvent): void {
  if (event.target === event.currentTarget) requestDismiss()
}

onMounted(async () => {
  await nextTick()
  const first = dialogRef.value?.querySelector<HTMLElement>('[data-autofocus]')
  ;(first ?? dialogRef.value)?.focus()
})
</script>

<template>
  <div
    class="absolute inset-0 z-20 flex items-center justify-center bg-overlay p-4"
    data-testid="pty-interrupt-overlay"
    @mousedown.stop="onBackdropMouseDown"
    @pointerdown.stop
  >
    <section
      ref="dialogRef"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      class="flex max-h-full w-full max-w-sm flex-col overflow-hidden rounded-md border border-line bg-surface text-ink shadow-paper focus:outline-none"
      @keydown.esc.stop="requestDismiss"
      @keydown.tab="trapFocus($event, dialogRef)"
    >
      <header class="flex shrink-0 items-start justify-between gap-3 border-b border-line px-5 py-3.5">
        <div class="min-w-0 flex-1">
          <h3 :id="titleId" class="text-balance text-control font-bold text-ink">
            {{ t('terminal.pane.interruptTitle') }}
          </h3>
          <p class="mt-0.5 text-pretty text-caption text-muted">
            {{ t('terminal.pane.interruptHint') }}
          </p>
        </div>
        <div class="flex shrink-0 items-center gap-1.5">
          <UiCloseButton v-if="!busy" @press="requestDismiss" />
        </div>
      </header>

      <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-5">
        <UiButton
          variant="primary"
          size="lg"
          class="w-full"
          data-autofocus
          data-testid="pty-interrupt-reload"
          :disabled="busy"
          @press="emit('reload')"
        >
          <UiIcon :icon="RotateCcw" :size="14" />
          <span>{{ t('terminal.pane.interruptReload') }}</span>
        </UiButton>
        <button
          type="button"
          data-testid="pty-interrupt-shell"
          :disabled="busy"
          :class="SECONDARY_ACTION_CLASSES"
          @click="emit('openShell')"
        >
          <UiIcon :icon="Terminal" :size="14" />
          <span>{{ t('terminal.pane.interruptShell') }}</span>
        </button>
        <UiButton
          variant="danger"
          size="lg"
          class="w-full"
          data-testid="pty-interrupt-close"
          :disabled="busy"
          @press="emit('close')"
        >
          <UiIcon :icon="X" :size="14" />
          <span>{{ t('terminal.pane.interruptClose') }}</span>
        </UiButton>
      </div>
    </section>
  </div>
</template>
