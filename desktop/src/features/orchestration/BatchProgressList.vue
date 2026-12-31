<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import { useProjects } from '../projects/useProjects'
import AgentPortrait from '../team/AgentPortrait.vue'
import { resolveAgentVisualState, type AgentVisualState } from '../team/agentVisualState'
import type { Agent, VokiaBatchProgress } from '../team/events'
import { useActiveTurns } from '../team/useActiveTurns'
import { useRoster } from '../team/useRoster'
import { batchKey, useOrchestration } from './useOrchestration'

const HEADER_GLYPH_SIZE = 16
const ROW_GLYPH_SIZE = 13

const { t } = useI18n()
const orchestration = useOrchestration()
const projects = useProjects()
const roster = useRoster()
const activeTurns = useActiveTurns()

const openBatches = computed(() =>
  [...orchestration.batches.values()].filter((batch) => batch.projectId === projects.selected?.id),
)

interface BatchStepRow {
  agent: Agent
  name: string
  status: 'returned' | 'running' | 'pending'
}

function stepRows(batch: VokiaBatchProgress): BatchStepRow[] {
  const agents = batch.dispatched?.length ? batch.dispatched : batch.running
  const returnedSet = new Set(batch.returnedAgents ?? [])
  const runningSet = new Set(batch.running)
  return agents.map((agent) => {
    const status = returnedSet.has(agent)
      ? 'returned'
      : runningSet.has(agent)
        ? 'running'
        : 'pending'
    return {
      agent,
      name: roster.nameOf(agent),
      status,
    }
  })
}

function runningVisualOf(batch: VokiaBatchProgress, agent: Agent): AgentVisualState {
  const turn = activeTurns.turns.find(
    (entry) => entry.kind === 'project' && entry.projectId === batch.projectId && entry.agentId === agent,
  )
  return turn?.visualState ?? resolveAgentVisualState({ state: 'thinking', agentName: roster.nameOf(agent) })
}

function isComplete(batch: VokiaBatchProgress): boolean {
  return batch.returned === batch.total && batch.total > 0
}
</script>

<template>
  <section
    v-if="openBatches.length > 0"
    :aria-label="t('orchestration.batch.ariaLabel')"
    class="flex flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-paper"
    data-testid="batch-progress-list"
  >
    <div
      v-for="batch in openBatches"
      :key="batchKey(batch)"
      class="flex flex-col gap-2"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="flex min-w-0 items-center gap-1.5 text-caption font-semibold text-ink">
          <UiStateGlyph
            :state="isComplete(batch) ? 'back' : 'waitTeam'"
            :tone="isComplete(batch) ? 'ok' : 'muted'"
            :wait-done="batch.returned"
            :wait-total="batch.total"
            :size="HEADER_GLYPH_SIZE"
          />
          <span class="truncate">{{ t('orchestration.batch.delegatedBy', { name: roster.nameOf(batch.leader) }) }}</span>
        </span>
        <span class="rounded-full bg-surface-2 px-2 py-0.5 text-tiny font-medium text-muted tabular-nums">
          {{ t('orchestration.batch.returnedCount', { returned: batch.returned, total: batch.total }) }}
        </span>
      </div>

      <ul v-if="stepRows(batch).length > 0" class="flex flex-col gap-1">
        <li
          v-for="row in stepRows(batch)"
          :key="row.agent"
          class="flex items-center justify-between gap-2 rounded-sm bg-surface-2/70 px-2.5 py-1.5 text-caption"
        >
          <span class="flex min-w-0 items-center gap-2">
            <AgentPortrait :who="row.agent" :size="18" />
            <span class="truncate font-medium text-ink">{{ row.name }}</span>
          </span>
          <span
            v-if="row.status === 'returned'"
            class="inline-flex shrink-0 items-center gap-1 text-tiny font-semibold text-ok"
          >
            <UiStateGlyph state="done" tone="ok" :size="ROW_GLYPH_SIZE" still />
            {{ t('orchestration.batch.returned') }}
          </span>
          <span
            v-else-if="row.status === 'running'"
            class="inline-flex shrink-0 items-center gap-1 text-tiny font-semibold text-accent"
          >
            <UiStateGlyph
              :state="runningVisualOf(batch, row.agent).glyph"
              :tone="runningVisualOf(batch, row.agent).tone"
              :still="runningVisualOf(batch, row.agent).still"
              :wait-done="runningVisualOf(batch, row.agent).waitDone"
              :wait-total="runningVisualOf(batch, row.agent).waitTotal"
              :size="ROW_GLYPH_SIZE"
            />
            {{ t('orchestration.batch.running') }}
          </span>
          <span
            v-else
            class="inline-flex shrink-0 items-center gap-1 text-tiny text-muted"
          >
            <UiStateGlyph state="queue" tone="muted" :size="ROW_GLYPH_SIZE" still />
            {{ t('orchestration.batch.pending') }}
          </span>
        </li>
      </ul>

      <p v-if="isComplete(batch)" class="text-small text-muted">{{ t('orchestration.batch.allReturned') }}</p>
    </div>
  </section>
</template>
