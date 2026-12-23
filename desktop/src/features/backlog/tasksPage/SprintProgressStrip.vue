<script setup lang="ts">
import { computed } from 'vue'
import { SPRINT_ALL_FILTER, SPRINT_NONE_FILTER } from '../backlogFilters'
import { useBacklog } from '../useBacklog'

const PERCENT = 100

// Mostra a sprint filtrada; sem filtro de sprint específico, a sprint ativa.
const props = defineProps<{ sprintFilter: string }>()
const backlog = useBacklog()

const sprint = computed(() => {
  const filtered = props.sprintFilter !== SPRINT_ALL_FILTER && props.sprintFilter !== SPRINT_NONE_FILTER
  return filtered ? (backlog.sprintById(props.sprintFilter) ?? null) : backlog.activeSprint
})
const percent = computed(() => {
  const current = sprint.value
  if (!current || current.totalItems <= 0) return 0
  return Math.round((current.doneItems / current.totalItems) * PERCENT)
})
</script>

<template>
  <div
    v-if="sprint"
    class="flex flex-wrap items-center gap-3 rounded-md border border-line bg-surface px-3 py-1.5 text-caption"
    data-testid="sprint-progress-strip"
  >
    <span class="font-semibold text-ink">{{ sprint.name }}</span>
    <span v-if="sprint.goal" class="hidden min-w-0 flex-1 truncate text-muted sm:block">{{ sprint.goal }}</span>
    <div class="ml-auto flex items-center gap-2">
      <div class="h-1.5 w-24 overflow-hidden rounded-full bg-surface-2">
        <div
          class="h-full rounded-full bg-ok transition-[width] duration-150 ease-out motion-reduce:transition-none"
          :style="{ width: `${percent}%` }"
        />
      </div>
      <span class="text-tiny text-muted tabular-nums">{{ sprint.doneItems }}/{{ sprint.totalItems }} ({{ percent }}%)</span>
    </div>
  </div>
</template>
