<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ArtifactMiniPreview from '../../artifacts/preview/ArtifactMiniPreview.vue'
import DecisionCard from '../../decisions/DecisionCard.vue'
import { useDecisions } from '../../decisions/useDecisions'
import { useProjects } from '../../projects/useProjects'
import { agentName } from '../agents'
import AutoPermissionGroup from '../AutoPermissionGroup.vue'
import MessageEntry from '../MessageEntry.vue'
import type { LinkedArtifact } from '../taskCard/taskCardApi'
import TaskRunCard from '../taskCard/TaskRunCard.vue'
import { useFeed } from '../useFeed'
import { messageKeyOf } from './messageKeys'
import type { ConversationScroll } from './useConversationScroll'
import type { ThreadRunCards } from './useThreadRunCards'

const HIGHLIGHT_MESSAGE_CLASSES = 'rounded-md bg-accent-soft/70 ring-1 ring-accent transition-colors'
const SEARCH_MATCH_CLASSES = 'rounded-md bg-accent-soft/30 transition-colors'

const props = defineProps<{
  scroll: ConversationScroll
  runCards: ThreadRunCards
  highlightedKey: string | null
  searchMatches: ReadonlySet<string>
  searchCurrentKey: string | null
}>()
const emit = defineEmits<{ openArtifact: [artifact: LinkedArtifact] }>()

const { t } = useI18n()
const feed = useFeed()
const projects = useProjects()
const decisions = useDecisions()

function messageClasses(key: string | undefined): string | false {
  if (key === undefined) return false
  if (props.highlightedKey === key || props.searchCurrentKey === key) return HIGHLIGHT_MESSAGE_CLASSES
  return props.searchMatches.has(key) && SEARCH_MATCH_CLASSES
}

function decisionCardOf(decisionId: number) {
  return (
    decisions.cards.find((card) => card.decisionId === decisionId) ??
    decisions.resolved.find((entry) => entry.decisionId === decisionId)?.card ??
    null
  )
}

function resolvedDecisionOf(decisionId: number) {
  return decisions.resolved.find((entry) => entry.decisionId === decisionId)
}

function precedingAgentMessage(index: number, decisionId: number) {
  const card = decisionCardOf(decisionId)
  if (!card) return null
  const list = props.scroll.virtual.visibleItems.value
  for (let i = index - 1; i >= 0; i -= 1) {
    const prev = list[i]
    if (!prev) break
    if (prev.type === 'decision') {
      const prevCard = decisionCardOf(prev.decisionId)
      if (prevCard?.agent === card.agent) continue
      return null
    }
    if (prev.type === 'entry' && prev.entry.type === 'message' && prev.entry.to === 'user' && prev.entry.from === card.agent) {
      return prev.entry
    }
    return null
  }
  return null
}
</script>

<template>
  <ol
    :ref="scroll.list"
    class="flex w-full min-w-0 flex-col gap-1.5"
    :style="{ paddingTop: `${scroll.virtual.virtualWindow.value.paddingTop}px`, paddingBottom: `${scroll.virtual.virtualWindow.value.paddingBottom}px` }"
  >
    <li v-for="(item, itemIndex) in scroll.virtual.visibleItems.value" :key="item.key" :ref="(element) => scroll.virtual.observeItem(item.key, element)">
      <template v-if="item.type === 'task-run'">
        <div
          v-if="runCards.byId.value.get(item.executionId) && projects.selected"
          :ref="(element) => runCards.bind(item.executionId, element)"
          class="my-1 scroll-mt-12"
        >
          <TaskRunCard
            :card="runCards.byId.value.get(item.executionId)!"
            :project-id="projects.selected.id"
            :absorbed="feed.absorbedByExecution.get(item.executionId) ?? []"
            @open-artifact="emit('openArtifact', $event)"
          />
        </div>
      </template>
      <div v-else-if="item.type === 'artifact'" class="flex flex-col gap-1.5 py-1" data-testid="thread-artifact">
        <p class="text-caption text-muted">
          {{
            t('taskCard.artifact.produced', {
              agent: item.artifact.author ? agentName(item.artifact.author) : t('artifacts.document.anonymousAuthor'),
              title: item.artifact.title,
            })
          }}
        </p>
        <ArtifactMiniPreview :artifact="item.artifact" @open="emit('openArtifact', $event)" />
      </div>
      <div v-else-if="item.type === 'group'" class="flex flex-col gap-2">
        <div
          v-for="(message, index) in item.messages"
          :key="index"
          :data-message-key="messageKeyOf(message)"
          :class="messageClasses(messageKeyOf(message))"
        >
          <MessageEntry :entry="message" />
        </div>
      </div>
      <AutoPermissionGroup v-else-if="item.type === 'permissions'" :agent="item.agent" :results="item.results" />
      <DecisionCard
        v-else-if="item.type === 'decision' && decisionCardOf(item.decisionId)"
        :card="decisionCardOf(item.decisionId)!"
        :resolved="resolvedDecisionOf(item.decisionId)"
        :attached="precedingAgentMessage(itemIndex, item.decisionId) !== null"
        :previous-text="precedingAgentMessage(itemIndex, item.decisionId)?.text"
        as-message
      />
      <div v-else-if="item.type === 'entry'" :data-message-key="messageKeyOf(item.entry)" :class="messageClasses(messageKeyOf(item.entry))">
        <MessageEntry :entry="item.entry" />
      </div>
    </li>
  </ol>
</template>
