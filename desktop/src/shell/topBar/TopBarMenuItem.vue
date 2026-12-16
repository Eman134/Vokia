<script setup lang="ts">
import { Check } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { CHECK_SIZE } from './topBarClasses'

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
      active ? 'bg-surface-2 font-semibold text-ink' : dimmed ? 'text-faint hover:bg-hover hover:text-ink' : 'text-muted hover:bg-hover hover:text-ink',
      INK_FOCUS_CLASSES,
    ]"
    @click="emit('select')"
  >
    <slot />
    <UiIcon v-if="active" :icon="Check" :size="CHECK_SIZE" class="shrink-0 text-accent" />
  </button>
</template>
