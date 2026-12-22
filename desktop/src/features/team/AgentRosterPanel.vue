<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from './AgentPortrait.vue'
import AgentProjectIcons from './AgentProjectIcons.vue'
import AgentPicker from '../agents/AgentPicker.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { sortByActivity } from './agentActivityOrder'
import { useRoster } from './useRoster'
import { useConnection } from './useConnection'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'
import { presenceOf } from './agentStateStyle'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import type { Agent } from './events'
import { useAgentControl } from '../panel/useAgentControl'
import { SAME_FOLDER_TEXT, worktreeFolder, type AgentCopy } from './agentCopies'
import { useAgentCopies } from './useAgentCopies'
import { useProjects } from '../projects/useProjects'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const QUEUE_BADGE_CLASSES =
  'absolute right-1.5 top-1 grid min-w-4 place-items-center rounded-full bg-accent-soft px-1 text-tiny font-semibold text-accent'
const CARD_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-md px-1.5 py-1 pr-7 text-left text-muted hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`
const COPY_CLASSES = `flex w-full cursor-pointer items-start gap-1.5 rounded-md border border-line px-2 py-1 text-left transition-colors hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const COPY_CONNECTOR_PATH = 'M5 3 C4.6 10 4.8 16 5.6 19.2 C8.5 20 13 19.7 17 19.4'
const COPY_THINKING_DOT_CLASSES = 'size-1 rounded-full bg-current animate-pulse motion-reduce:animate-none'

const { t } = useI18n()
const connection = useConnection()
const feed = useFeed()
const requests = useRequests()
const roster = useRoster()
const control = useAgentControl()
const agentCopies = useAgentCopies()
const projects = useProjects()

// Cópias surgem e somem com os turnos: recarrega quando o projeto ou o estado de algum agente muda.
watch(
  [() => projects.selected?.id, () => feed.states],
  () => void agentCopies.load(),
  { immediate: true, deep: true },
)

const orderedAgents = computed(() => sortByActivity(roster.agents, feed.feed))

const queuedCounts = computed<Record<string, number>>(() => {
  const counts: Record<string, number> = {}
  for (const entry of requests.queue) {
    counts[entry.to] = (counts[entry.to] ?? 0) + 1
  }
  return counts
})

function presence(agent: Agent) {
  return presenceOf(feed.stateOf(agent), control.isPaused(agent))
}

function copiesLabel(count: number): string {
  return t('team.sidebar.copyCount', { count })
}

function queueCountLabel(count: number): string {
  return t('team.composer.inQueue', { count })
}

function onPickAgent(agentId: Agent | null): void {
  if (agentId) requests.requestMention(agentId)
}

// A cópia não tem conversa própria: leva ao card ou ao canal em que está trabalhando.
function openCopy(copy: AgentCopy): void {
  agentCopies.select(copy.id)
  if (copy.itemId) {
    feed.showScreen({ kind: 'thread', itemId: copy.itemId })
    return
  }
  const channelId = feed.stateChannel[copy.id] ?? GENERAL_CHANNEL_ID
  feed.showScreen({ kind: 'channel', channel: channelId === GENERAL_CHANNEL_ID ? GENERAL_CHANNEL_NAME : channelId })
}

function isCopyThinking(copyId: string): boolean {
  const state = feed.stateOf(copyId)
  return !control.isPaused(copyId) && (state === 'thinking' || state === 'sending')
}
</script>

<template>
  <div>
  <div class="mb-1 flex items-center justify-between gap-1.5">
    <h2 class="text-small font-semibold text-muted">{{ t('team.sidebar.agents') }}</h2>
    <AgentPicker
      v-if="roster.agents.length > 0"
      :model-value="null"
      :counts="queuedCounts"
      :count-label="queueCountLabel"
      busy-first
      floating="fixed"
      trigger-variant="ghost"
      trigger-class="h-6 px-1.5 text-tiny"
      :label="t('team.sidebar.mention')"
      :title="t('team.sidebar.searchAndMention')"
      test-id="agent-list-picker"
      @select="onPickAgent"
    >
      <template #trigger>
        <svg
          class="size-3 shrink-0"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <circle cx="11" cy="11" r="8" />
          <line x1="21" y1="21" x2="16.65" y2="16.65" />
        </svg>
        <span>{{ t('team.sidebar.search') }}</span>
      </template>
    </AgentPicker>
  </div>
  <ul class="flex flex-col gap-0.5">
    <li v-for="agent in orderedAgents" :key="agent.id">
      <div class="relative">
        <button
          type="button"
          :class="CARD_CLASSES"
          :aria-label="`${t('team.sidebar.mention')} ${agent.name}`"
          :disabled="connection.checking"
          @click="requests.requestMention(agent.id)"
        >
          <span class="relative flex shrink-0" aria-hidden="true">
            <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZES.stack" live animated />
          </span>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="flex min-w-0 items-center gap-1.5 text-label font-semibold">
              <span class="truncate">{{ agent.name }}</span>
              <AgentProjectIcons :agent="agent.id" />
              <span v-if="agentCopies.copiesOf(agent.id).length" class="ml-auto shrink-0 whitespace-nowrap text-tiny font-normal text-muted">
                {{ copiesLabel(agentCopies.copiesOf(agent.id).length) }}
              </span>
            </span>
            <span class="flex min-w-0 items-center gap-1 text-tiny text-ink">
              <span class="size-1.5 shrink-0 rounded-full" :class="presence(agent.id).dot" />
              <span class="shrink-0">{{ presence(agent.id).label }}</span>
              <span class="truncate text-muted">· {{ agent.role }}</span>
            </span>
          </span>
        </button>
        <span
          v-if="requests.queuedFor(agent.id).length > 0"
          :class="QUEUE_BADGE_CLASSES"
          :title="t('team.composer.inQueue', { count: requests.queuedFor(agent.id).length })"
        >
          {{ requests.queuedFor(agent.id).length }}
        </span>
      </div>
      <ul
        v-if="agentCopies.copiesOf(agent.id).length"
        :aria-label="t('team.sidebar.copiesOf', { name: agent.name })"
        class="mt-0.5 ml-2 flex flex-col gap-0.5"
      >
        <li v-for="copy in agentCopies.copiesOf(agent.id)" :key="copy.id">
          <button
            type="button"
            :class="COPY_CLASSES"
            @click="openCopy(copy)"
          >
            <svg
              viewBox="0 0 20 24"
              class="mt-0.5 h-5 w-4 shrink-0 text-muted"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              aria-hidden="true"
            >
              <path :d="COPY_CONNECTOR_PATH" />
            </svg>
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="flex items-center justify-between gap-2">
                <span class="text-label font-semibold text-ink">{{ agent.name }} {{ copy.number }}</span>
                <span
                  v-if="isCopyThinking(copy.id)"
                  class="inline-flex shrink-0 items-center gap-0.5 text-ink-pen"
                  :title="presence(copy.id).label"
                  :aria-label="presence(copy.id).label"
                >
                  <span :class="COPY_THINKING_DOT_CLASSES" />
                  <span :class="[COPY_THINKING_DOT_CLASSES, '[animation-delay:150ms]']" />
                  <span :class="[COPY_THINKING_DOT_CLASSES, '[animation-delay:300ms]']" />
                </span>
                <span
                  v-else
                  class="size-1.5 shrink-0 rounded-full"
                  :class="presence(copy.id).dot"
                  :title="presence(copy.id).label"
                />
              </span>
              <span v-if="copy.itemId" class="truncate text-tiny text-muted">
                {{ copy.itemId }}<template v-if="copy.itemTitle"> · {{ copy.itemTitle }}</template>
              </span>
              <span class="truncate font-mono text-tiny text-muted">
                {{ copy.worktreePath ? worktreeFolder(copy.worktreePath) : SAME_FOLDER_TEXT }}
              </span>
            </span>
          </button>
        </li>
      </ul>
    </li>
  </ul>
  </div>
</template>
