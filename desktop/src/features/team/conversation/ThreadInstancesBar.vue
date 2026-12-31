<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import { useAgentControl } from '../../panel/useAgentControl'
import { useProjects } from '../../projects/useProjects'
import { agentName } from '../agents'
import { resolveAgentVisualState, resolveTurnStatusText, type AgentVisualState } from '../agentVisualState'
import { withAgentName } from '../agentVisualText'
import AgentPortrait from '../AgentPortrait.vue'
import { useActiveTurns } from '../useActiveTurns'
import { useFeed } from '../useFeed'
import type { TaskThread } from '../useThreads'
import { PILL_ACTIVE_CLASSES, PILL_IDLE_CLASSES } from './conversationClasses'

const PILL_CLASSES = 'inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2 py-0.5 text-tiny font-medium transition-colors'
const ALL_IDLE_CLASSES = 'border-line bg-surface-2 text-muted hover:text-ink'
const PARTICIPANT_PORTRAIT_SIZE = 16
const PARTICIPANT_GLYPH_SIZE = 13

// Filtros da thread por participante e por subthread; o filtro de agente e o de subthread se combinam.
const props = defineProps<{ thread: TaskThread; agent?: string; subItemId?: string }>()

const { t } = useI18n()
const feed = useFeed()
const projects = useProjects()
const activeTurns = useActiveTurns()
const control = useAgentControl()

const participantRows = computed(() => {
  const projectId = projects.selected?.id ?? null
  return props.thread.participants.map((id) => {
    const name = agentName(id)
    const turn = activeTurns.turns.find(
      (entry) => entry.kind === 'project' && entry.projectId === projectId && entry.agentId === id,
    )
    const visual: AgentVisualState =
      turn?.visualState ??
      resolveAgentVisualState({
        paused: control.isPaused(id, projectId),
        state: feed.stateOf(id),
        agentName: name,
        activity: feed.liveActivityOf(id),
      })
    const title =
      visual.kind === 'idle'
        ? name
        : withAgentName(name, visual, turn?.stepLabel ?? resolveTurnStatusText(visual, t), ' · ')
    return { id, name, visual, title }
  })
})

function show(filters: { agent?: string; subItemId?: string }): void {
  feed.showScreen({ kind: 'thread', itemId: props.thread.itemId, ...filters })
}
</script>

<template>
  <div class="z-20 flex shrink-0 flex-col gap-1.5 border-b border-line bg-surface px-4 py-2" :aria-label="t('team.threadPanelAria')" data-testid="thread-instances-bar">
    <div v-if="participantRows.length > 0" class="flex flex-wrap items-center gap-1.5">
      <button type="button" :class="[PILL_CLASSES, !agent ? PILL_ACTIVE_CLASSES : ALL_IDLE_CLASSES]" @click="show({ subItemId })">
        {{ t('team.allParticipants', { count: participantRows.length }) }}
      </button>
      <button
        v-for="row in participantRows"
        :key="row.id"
        type="button"
        :class="[PILL_CLASSES, agent === row.id ? PILL_ACTIVE_CLASSES : PILL_IDLE_CLASSES]"
        :title="row.title"
        @click="show({ agent: row.id, subItemId })"
      >
        <AgentPortrait :who="row.id" :size="PARTICIPANT_PORTRAIT_SIZE" />
        <span>{{ row.name }}</span>
        <UiStateGlyph
          v-if="row.visual.kind !== 'idle'"
          :state="row.visual.glyph"
          :tone="row.visual.tone"
          :still="row.visual.still"
          :wait-done="row.visual.waitDone"
          :wait-total="row.visual.waitTotal"
          :size="PARTICIPANT_GLYPH_SIZE"
        />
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
