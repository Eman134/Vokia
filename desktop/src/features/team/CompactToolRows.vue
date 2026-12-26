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
import ActivityRow from './ActivityRow.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const COMPACT_THRESHOLD = 3
const MAX_TRAILING_RUNNING = 2

const props = defineProps<{
  tools: readonly ToolActivity[]
  rows: readonly ActivityRowModel[]
  cardTitleOf: CardTitleOf
  agentNameOf: AgentNameOf
  criterionTextOf?: CriterionTextOf
}>()

const expanded = ref(false)
const listId = useId()

const split = computed(() => {
  if (props.rows.length < COMPACT_THRESHOLD) {
    return { compactedRows: [] as ActivityRowModel[], summary: '', activeRows: props.rows }
  }
  let trailing = 0
  for (let i = props.tools.length - 1; i >= 0 && trailing < MAX_TRAILING_RUNNING; i -= 1) {
    if (props.tools[i]?.status === 'running') {
      trailing += 1
    } else {
      break
    }
  }
  const compactedTools = trailing > 0 ? props.tools.slice(0, props.tools.length - trailing) : props.tools
  const activeTools = trailing > 0 ? props.tools.slice(-trailing) : []

  // Nunca engole um comando em execução no resumo recolhido: só compacta quando há
  // pelo menos COMPACT_THRESHOLD ferramentas concluídas antes das que estão rodando.
  if (compactedTools.length >= COMPACT_THRESHOLD) {
    return {
      compactedRows: activityRows(compactedTools, props.cardTitleOf, props.agentNameOf, props.criterionTextOf),
      summary: activitySentence(compactedTools),
      activeRows: activityRows(activeTools, props.cardTitleOf, props.agentNameOf, props.criterionTextOf),
    }
  }

  return {
    compactedRows: [] as ActivityRowModel[],
    summary: '',
    activeRows: props.rows,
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
