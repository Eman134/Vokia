<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { agentName } from '../agents'
import AgentPortrait from '../AgentPortrait.vue'
import type { TaskThread } from '../useThreads'
import { useFeed } from '../useFeed'
import { PILL_ACTIVE_CLASSES, PILL_IDLE_CLASSES } from './conversationClasses'

const PILL_CLASSES = 'inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2 py-0.5 text-tiny font-medium transition-colors'
const ALL_IDLE_CLASSES = 'border-line bg-surface-2 text-muted hover:text-ink'
const PARTICIPANT_PORTRAIT_SIZE = 16
const WORKING_STATES = new Set(['thinking', 'sending'])

// Filtros da thread por participante e por subthread; o filtro de agente e o de subthread se combinam.
const props = defineProps<{ thread: TaskThread; agent?: string; subItemId?: string }>()

const { t } = useI18n()
const feed = useFeed()

function show(filters: { agent?: string; subItemId?: string }): void {
  feed.showScreen({ kind: 'thread', itemId: props.thread.itemId, ...filters })
}
</script>

<template>
  <div class="z-20 flex shrink-0 flex-col gap-1.5 border-b border-line bg-surface px-4 py-2" :aria-label="t('team.threadPanelAria')" data-testid="thread-instances-bar">
    <div v-if="thread.participants.length > 0" class="flex flex-wrap items-center gap-1.5">
      <button type="button" :class="[PILL_CLASSES, !agent ? PILL_ACTIVE_CLASSES : ALL_IDLE_CLASSES]" @click="show({ subItemId })">
        {{ t('team.allParticipants', { count: thread.participants.length }) }}
      </button>
      <button
        v-for="participant in thread.participants"
        :key="participant"
        type="button"
        :class="[PILL_CLASSES, agent === participant ? PILL_ACTIVE_CLASSES : PILL_IDLE_CLASSES]"
        @click="show({ agent: participant, subItemId })"
      >
        <AgentPortrait :who="participant" :size="PARTICIPANT_PORTRAIT_SIZE" />
        <span>{{ agentName(participant) }}</span>
        <span v-if="WORKING_STATES.has(feed.stateOf(participant))" class="size-1.5 rounded-full bg-ok motion-safe:animate-pulse" aria-hidden="true" />
      </button>
    </div>
    <div v-if="thread.subthreads.length > 0" class="flex flex-wrap items-center gap-1.5" data-testid="thread-subthreads-bar">
      <span class="text-tiny font-medium text-muted">{{ t('team.subthreads') }}</span>
      <button
        v-for="sub in thread.subthreads"
        :key="sub.itemId"
        type="button"
        :class="[PILL_CLASSES, 'max-w-64 px-2.5', subItemId === sub.itemId ? PILL_ACTIVE_CLASSES : PILL_IDLE_CLASSES]"
        :title="sub.title"
        @click="show({ agent, subItemId: subItemId === sub.itemId ? undefined : sub.itemId })"
      >
        <span class="shrink-0 font-mono" :class="subItemId === sub.itemId ? 'text-bg/75' : 'text-muted'">{{ sub.publicId ?? sub.itemId }}</span>
        <span class="truncate">{{ sub.title }}</span>
      </button>
    </div>
  </div>
</template>
