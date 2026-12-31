<script setup lang="ts">
import { INK_FOCUS_CLASSES, handReveal } from './handDrawn'
import UiHandLine from './UiHandLine.vue'

const props = withDefaults(
  defineProps<{
    label: string
    selected?: boolean
    kind?: 'option' | 'add'
  }>(),
  { kind: 'option' },
)
const emit = defineEmits<{ press: [] }>()

const BASE_CLASSES =
  `group relative inline-flex min-h-7 min-w-0 max-w-full cursor-pointer items-center rounded-full px-3 text-left text-label font-medium wrap-break-word ${INK_FOCUS_CLASSES}`
const OPTION_CLASSES: Record<'selected' | 'unselected', string> = {
  selected: 'pt-1 pb-2 bg-surface-2 text-ink',
  unselected: 'pt-1 pb-2 bg-surface-2 text-muted hover:text-ink',
}
const ADD_CLASSES = 'py-1 border border-dashed border-line text-muted hover:border-faint hover:text-ink'
const MARK_CLASSES = 'absolute bottom-0.5 left-3.5 h-1 w-[calc(100%-1.75rem)] text-ink-pen'
</script>

<template>
  <button
    type="button"
    :class="[
      BASE_CLASSES,
      kind === 'add' ? ADD_CLASSES : OPTION_CLASSES[selected ? 'selected' : 'unselected'],
    ]"
    :aria-pressed="kind === 'option' ? selected : undefined"
    @click="emit('press')"
  >
    {{ label }}
    <UiHandLine v-if="kind === 'option'" :class="[MARK_CLASSES, handReveal(props.selected === true)]" />
  </button>
</template>
