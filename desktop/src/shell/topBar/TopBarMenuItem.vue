<script setup lang="ts">
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../ui/handDrawn'

withDefaults(defineProps<{ active: boolean; dimmed?: boolean; gapClass?: string }>(), { dimmed: false, gapClass: 'gap-2' })
const emit = defineEmits<{ select: [] }>()

const BASE_CLASSES = 'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-small transition-colors'
</script>

<template>
  <button
    type="button"
    role="menuitem"
    :class="[
      BASE_CLASSES,
      gapClass,
      active ? SELECTED_ROW_CLASSES : dimmed ? 'text-faint hover:bg-hover hover:text-ink' : 'text-muted hover:bg-hover hover:text-ink',
      INK_FOCUS_CLASSES,
    ]"
    @click="emit('select')"
  >
    <slot />
    <UiSelectionMark v-if="active" />
  </button>
</template>
