<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import type { TurnActivity } from './events'
import { activityRows, activitySentence, summarizeThinking, thinkingRow, type AgentNameOf, type CardTitleOf, type CriterionTextOf } from './activitySummary'
import ActivityRow from './ActivityRow.vue'
import CompactToolRows from './CompactToolRows.vue'
import MarkdownText from './MarkdownText.vue'
import { useBacklog } from '../backlog/useBacklog'
import { useRoster } from './useRoster'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const props = defineProps<{ activity: TurnActivity; live?: boolean }>()

const backlog = useBacklog()
const roster = useRoster()
const open = ref(false)
const listId = useId()
const thinkingOpen = ref(false)
const thinkingListId = useId()
const sentence = computed(() => activitySentence(props.activity.tools))
const cardTitleOf: CardTitleOf = (cardId) => backlog.items.find((item) => item.id === cardId)?.title
const agentNameOf: AgentNameOf = (id) => roster.profileOf(id)?.name
const criterionTextOf: CriterionTextOf = (artifactId, criterionId) => {
  const normalizedId = artifactId?.replace(/^plano-/, '')
  const item = normalizedId ? backlog.items.find((entry) => entry.id === normalizedId || entry.id === artifactId) : undefined
  return item?.criteria?.find((criterion) => criterion.id === criterionId)?.text
}
const rows = computed(() => activityRows(props.activity.tools, cardTitleOf, agentNameOf, criterionTextOf))
const thinkingSummary = computed(() =>
  props.activity.thinkingText ? summarizeThinking(props.activity.thinkingText) : '',
)
</script>

<template>
  <div class="mt-0.5 flex min-w-0 max-w-full flex-col gap-1 text-caption text-muted" data-testid="activity-run">
    <div v-if="!live && (activity.thinkingMs !== undefined || thinkingSummary)" class="flex flex-col gap-1" data-testid="activity-thinking">
      <div class="flex min-w-0 flex-wrap items-baseline gap-x-1.5 gap-y-0.5">
        <ul v-if="activity.thinkingMs !== undefined" class="flex shrink-0 flex-col">
          <ActivityRow :row="thinkingRow(activity.thinkingMs)" />
        </ul>
        <button
          v-if="thinkingSummary"
          type="button"
          class="min-w-0 max-w-full cursor-pointer text-left italic text-muted/85 transition-colors hover:text-ink line-clamp-2"
          :class="INK_FOCUS_CLASSES"
          :aria-expanded="thinkingOpen"
          :aria-controls="thinkingListId"
          :title="thinkingSummary"
          data-testid="activity-thinking-toggle"
          @click="thinkingOpen = !thinkingOpen"
        >
          {{ activity.thinkingMs !== undefined ? `· ${thinkingSummary}` : thinkingSummary }}
        </button>
      </div>
      <div
        v-if="thinkingOpen && activity.thinkingText"
        :id="thinkingListId"
        class="max-h-40 min-w-0 overflow-y-auto rounded-sm border border-line/60 bg-surface-2/40 px-2.5 py-1.5 pl-3 text-meta italic text-muted"
        data-testid="activity-thinking-text"
      >
        <MarkdownText :text="activity.thinkingText" agent-mentions />
      </div>
    </div>
    <ul v-if="live && rows.length > 0" class="flex min-w-0 flex-col gap-1" data-testid="activity-live">
      <CompactToolRows
        :tools="activity.tools"
        :rows="rows"
        :card-title-of="cardTitleOf"
        :agent-name-of="agentNameOf"
        :criterion-text-of="criterionTextOf"
      />
    </ul>
    <template v-else-if="rows.length > 0">
      <button
        type="button"
        class="flex w-fit max-w-full min-w-0 cursor-pointer items-center gap-1.5 text-left transition-colors duration-150 hover:text-ink motion-reduce:transition-none"
        :class="INK_FOCUS_CLASSES"
        :aria-expanded="open"
        :aria-controls="listId"
        data-testid="activity-toggle"
        @click="open = !open"
      >
        <span class="wrap-break-word min-w-0 tabular-nums" data-testid="activity-sentence">{{ sentence }}</span>
        <span
          class="inline-block text-tiny transition-transform duration-150 motion-reduce:transition-none"
          :class="open && 'rotate-90'"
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
        <ul v-show="open" :id="listId" class="flex min-w-0 flex-col gap-1 pl-4">
          <ActivityRow v-for="row in rows" :key="row.id" :row="row" />
        </ul>
      </Transition>
    </template>
  </div>
</template>
