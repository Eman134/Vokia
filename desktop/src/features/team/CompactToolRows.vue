<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import type { ToolActivity } from './events'
import {
  activityRows,
  activitySentence,
  type ActivityRowModel,
  type AgentNameOf,
  type CardTitleOf,
  type CriterionTextOf,
} from './activitySummary'
import { useToolGroupingDelay } from './activity/useToolGroupingDelay'
import ActivityRow from './ActivityRow.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const props = defineProps<{
  tools: readonly ToolActivity[]
  rows: readonly ActivityRowModel[]
  cardTitleOf: CardTitleOf
  agentNameOf: AgentNameOf
  criterionTextOf?: CriterionTextOf
}>()

const expanded = ref(false)
const listId = useId()

function rowsOf(tools: readonly ToolActivity[]): ActivityRowModel[] {
  return activityRows(tools, props.cardTitleOf, props.agentNameOf, props.criterionTextOf)
}

const groupedCount = useToolGroupingDelay(() => props.tools, rowsOf)

const split = computed(() => {
  if (groupedCount.value === 0) {
    return { compactedRows: [] as ActivityRowModel[], summary: '', activeRows: props.rows }
  }
  const compactedTools = props.tools.slice(0, groupedCount.value)
  return {
    compactedRows: rowsOf(compactedTools),
    summary: activitySentence(compactedTools),
    activeRows: rowsOf(props.tools.slice(groupedCount.value)),
  }
})
</script>

<template>
  <Transition
    enter-active-class="transition-opacity duration-200 ease-out motion-reduce:transition-none"
    enter-from-class="opacity-0"
    enter-to-class="opacity-100"
    leave-active-class="transition-opacity duration-150 ease-in motion-reduce:transition-none"
    leave-from-class="opacity-100"
    leave-to-class="opacity-0"
  >
    <li v-if="split.compactedRows.length > 0" key="compact-summary" class="list-none [contain:layout_style]">
      <button
        type="button"
        class="flex w-fit max-w-full min-w-0 cursor-pointer items-center gap-1.5 rounded-sm py-0.5 text-left tabular-nums transition-colors duration-150 hover:text-ink motion-reduce:transition-none"
        :class="INK_FOCUS_CLASSES"
        :aria-expanded="expanded"
        :aria-controls="listId"
        data-testid="activity-live-compact-toggle"
        @click="expanded = !expanded"
      >
        <span class="min-w-0 wrap-break-word">{{ split.summary }}</span>
        <span
          class="inline-block text-tiny transition-transform duration-150 motion-reduce:transition-none"
          :class="expanded && 'rotate-90'"
          aria-hidden="true"
        >▸</span>
      </button>
      <Transition
        enter-active-class="transition-all duration-200 ease-out motion-reduce:transition-none"
        enter-from-class="opacity-0 -translate-y-0.5"
        enter-to-class="opacity-100 translate-y-0"
        leave-active-class="transition-all duration-150 ease-in motion-reduce:transition-none"
        leave-from-class="opacity-100 translate-y-0"
        leave-to-class="opacity-0 -translate-y-0.5"
      >
        <ul v-show="expanded" :id="listId" class="mt-1 flex min-w-0 flex-col gap-1 pl-4">
          <ActivityRow v-for="row in split.compactedRows" :key="row.id" :row="row" />
        </ul>
      </Transition>
    </li>
  </Transition>
  <TransitionGroup
    enter-active-class="transition-all duration-200 ease-out motion-reduce:transition-none"
    enter-from-class="opacity-0 translate-y-0.5"
    enter-to-class="opacity-100 translate-y-0"
    leave-active-class="transition-opacity duration-150 ease-in motion-reduce:transition-none"
    leave-from-class="opacity-100"
    leave-to-class="opacity-0"
  >
    <ActivityRow v-for="row in split.activeRows" :key="row.id" :row="row" />
  </TransitionGroup>
</template>
