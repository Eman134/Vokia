<script lang="ts">
export type ModalSize = 'sm' | 'md' | 'lg' | 'xl' | '2xl'
</script>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { trapFocus } from '../features/backlog/dialogFocus'
import UiCloseButton from './UiCloseButton.vue'

const SIZE_CLASSES: Record<ModalSize, string> = {
  sm: 'max-w-sm',
  md: 'max-w-lg',
  lg: 'max-w-2xl',
  xl: 'max-w-4xl',
  '2xl': 'max-w-5xl',
}

const Z_INDEX_CLASSES = {
  modal: 'z-50',
  confirm: 'z-60',
  top: 'z-70',
} as const

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    subtitle?: string
    size?: ModalSize
    zIndex?: 'modal' | 'confirm' | 'top'
    testId?: string
    busy?: boolean
    closable?: boolean
    showCloseButton?: boolean
    closeOnBackdrop?: boolean
    initialFocus?: 'dialog' | 'first-input'
    bodyClass?: string
    dialogClass?: string
    blurred?: boolean
  }>(),
  {
    subtitle: undefined,
    size: 'md',
    zIndex: 'modal',
    testId: undefined,
    busy: false,
    closable: true,
    showCloseButton: true,
    closeOnBackdrop: true,
    initialFocus: 'dialog',
    bodyClass: undefined,
    dialogClass: undefined,
    blurred: false,
  },
)

const emit = defineEmits<{
  close: []
}>()

const titleId = useId()
const dialogRef = ref<HTMLElement>()
let previousFocus: HTMLElement | null = null

function requestClose(): void {
  if (props.busy || !props.closable) return
  emit('close')
}

function onBackdropMouseDown(): void {
  if (!props.closeOnBackdrop) return
  requestClose()
}

function onWindowKeydown(event: KeyboardEvent): void {
  if (!props.open || event.key !== 'Escape') return
  // Se outro diálogo com z-index maior estiver aberto acima, deixa ele tratar primeiro.
  const dialogs = document.querySelectorAll<HTMLElement>('[role="dialog"][aria-modal="true"]')
  if (dialogs.length > 0 && dialogs[dialogs.length - 1] !== dialogRef.value) return
  event.stopPropagation()
  requestClose()
}

watch(
  () => props.open,
  async (isOpen) => {
    if (isOpen) {
      previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
      window.addEventListener('keydown', onWindowKeydown)
      await nextTick()
      if (props.initialFocus === 'first-input') {
        const first = dialogRef.value?.querySelector<HTMLElement>('input, textarea, select, [data-autofocus]')
        ;(first ?? dialogRef.value)?.focus()
      } else {
        dialogRef.value?.focus()
      }
    } else {
      window.removeEventListener('keydown', onWindowKeydown)
      if (previousFocus) {
        previousFocus.focus()
        previousFocus = null
      }
    }
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onWindowKeydown)
  if (previousFocus) {
    previousFocus.focus()
    previousFocus = null
  }
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      :class="[
        'fixed inset-0 flex items-center justify-center bg-overlay p-4',
        Z_INDEX_CLASSES[zIndex],
        blurred && 'backdrop-blur-md',
      ]"
      @mousedown.self="onBackdropMouseDown"
      @pointerdown.stop
    >
      <section
        ref="dialogRef"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        :data-testid="testId"
        tabindex="-1"
        :class="[
          'flex max-h-[90vh] w-full flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper focus:outline-none',
          SIZE_CLASSES[size],
          dialogClass,
        ]"
        @keydown.esc.stop="requestClose"
        @keydown.tab="trapFocus($event, dialogRef)"
      >
        <header class="flex shrink-0 items-start justify-between gap-3 border-b border-line px-5 py-3.5">
          <div class="min-w-0 flex-1">
            <h3 :id="titleId" class="text-balance text-control font-bold text-ink">{{ title }}</h3>
            <p v-if="subtitle" class="mt-0.5 text-pretty text-caption text-muted">{{ subtitle }}</p>
            <slot name="subtitle" />
          </div>
          <div class="flex shrink-0 items-center gap-1.5">
            <slot name="header-actions" />
            <UiCloseButton v-if="closable && showCloseButton && !busy" @press="requestClose" />
          </div>
        </header>
        <div :class="['min-h-0 flex-1 overflow-y-auto p-5', bodyClass]">
          <slot />
        </div>
        <footer v-if="$slots.footer" class="flex shrink-0 flex-wrap items-center justify-end gap-2 border-t border-line px-5 py-3.5">
          <slot name="footer" />
        </footer>
      </section>
    </div>
  </Teleport>
</template>
