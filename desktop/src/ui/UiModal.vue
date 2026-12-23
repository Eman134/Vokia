<script lang="ts">
export type ModalSize = 'sm' | 'md' | 'lg' | 'xl'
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
}

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    size?: ModalSize
    zIndex?: 'modal' | 'confirm'
    testId?: string
  }>(),
  {
    size: 'md',
    zIndex: 'modal',
    testId: undefined,
  },
)

const emit = defineEmits<{
  close: []
}>()

const titleId = useId()
const dialogRef = ref<HTMLElement>()
let previousFocus: HTMLElement | null = null

watch(
  () => props.open,
  async (isOpen) => {
    if (isOpen) {
      previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
      await nextTick()
      dialogRef.value?.focus()
    } else if (previousFocus) {
      previousFocus.focus()
      previousFocus = null
    }
  },
  { immediate: true },
)

onBeforeUnmount(() => {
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
        zIndex === 'confirm' ? 'z-60' : 'z-50',
      ]"
      @click.self="emit('close')"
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
        ]"
        @keydown.esc.stop="emit('close')"
        @keydown.tab="trapFocus($event, dialogRef)"
      >
        <header class="flex items-center justify-between gap-2 border-b border-line px-4 py-3">
          <h3 :id="titleId" class="text-control font-bold text-ink">{{ title }}</h3>
          <div class="flex items-center gap-1.5">
            <slot name="header-actions" />
            <UiCloseButton @press="emit('close')" />
          </div>
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto p-4">
          <slot />
        </div>
        <footer v-if="$slots.footer" class="flex items-center justify-end gap-2 border-t border-line px-4 py-3">
          <slot name="footer" />
        </footer>
      </section>
    </div>
  </Teleport>
</template>
