<script setup lang="ts">
import type { ReasoningEffort } from '../../team/teamApi'
import { EFFORT_LABELS } from '../providerModelCatalog'
import { SEGMENT_ACTIVE_CLASSES, SEGMENT_IDLE_CLASSES } from './modelPickerStyle'

const SEGMENT_CLASSES = 'cursor-pointer rounded-sm py-0.5 text-tiny font-medium transition-colors disabled:cursor-not-allowed'

defineProps<{ levels: readonly ReasoningEffort[]; current: ReasoningEffort | null; disabled: boolean; wide?: boolean }>()
const emit = defineEmits<{ pick: [level: ReasoningEffort] }>()
</script>

<template>
  <div class="inline-flex shrink-0 items-center rounded-sm border border-line bg-surface-2 p-0.5">
    <button
      v-for="level in levels"
      :key="level"
      type="button"
      :disabled="disabled"
      :aria-pressed="current === level"
      :data-effort="level"
      :class="[SEGMENT_CLASSES, wide ? 'px-2' : 'px-1.5', current === level ? SEGMENT_ACTIVE_CLASSES : SEGMENT_IDLE_CLASSES]"
      @click="emit('pick', level)"
    >
      {{ EFFORT_LABELS[level] }}
    </button>
  </div>
</template>
