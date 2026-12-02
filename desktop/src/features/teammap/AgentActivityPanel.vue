<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../team/AgentPortrait.vue'
import UiBadge from '../../ui/UiBadge.vue'
import UiHandDivider from '../../ui/UiHandDivider.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import { useOrchestration } from '../orchestration/useOrchestration'
import { presenceOf } from '../team/agentStateStyle'
import type { Agent, AgentState } from '../team/events'
import { projectAgentKey } from '../team/projectAgentKey'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { useAgentControl } from '../panel/useAgentControl'
import { ACTIVITY_COPY } from './activityCopy'
import type { AgentRun } from './agentActivity'
import { useAgentActivity } from './useAgentActivity'

const PORTRAIT_SIZE = 28
const MARKER_CLASSES = 'absolute -left-8 top-1 grid size-5 place-items-center text-ink'
const MARKER_CIRCLE_CLASSES = 'pointer-events-none absolute inset-0 size-full'
// Cada estado tem selo (marca-texto + forma) no UiBadge; pausado cai no neutro, como na tela Agora.
const BADGE_BY_STATE: Record<AgentState, 'trabalhando' | 'precisa de você' | 'livre'> = {
  waiting: 'precisa de você',
  thinking: 'trabalhando',
  sending: 'trabalhando',
  idle: 'livre',
}
// Do que mais pede atenção ao que menos: o card mostra o estado de maior prioridade entre as execuções.
const STATE_PRIORITY: readonly AgentState[] = ['waiting', 'thinking', 'sending', 'idle']

const props = defineProps<{ agents: readonly Agent[] }>()

const { t } = useI18n()
const feed = useFeed()
const roster = useRoster()
const control = useAgentControl()
const activity = useAgentActivity()
const orchestration = useOrchestration()

// Estado de cada execução vem do feed; muda a qualquer momento, então recarrega junto com ele.
watch([() => feed.states, () => feed.activity], () => void activity.load(), { immediate: true, deep: true })

interface ActivityGroup {
  id: string
  name: string
  entries: { agent: Agent; maxInstances: number }[]
}

const teamGroups = computed<ActivityGroup[]>(() => {
  const agentSet = new Set(props.agents)
  const snapshot = orchestration.snapshot
  if (!snapshot || snapshot.teams.length === 0) {
    return props.agents.length > 0
      ? [{ id: 'geral', name: '', entries: props.agents.map((agent) => ({ agent, maxInstances: 1 })) }]
      : []
  }

  const placed = new Set<Agent>()
  const groups: ActivityGroup[] = []

  for (const team of snapshot.teams) {
    const teamPlacements = snapshot.placements.filter(
      (p) => p.teamId === team.id && agentSet.has(p.agentId),
    )
    if (teamPlacements.length === 0) continue
    const entries: { agent: Agent; maxInstances: number }[] = []
    for (const placement of teamPlacements) {
      if (placed.has(placement.agentId)) continue
      placed.add(placement.agentId)
      entries.push({ agent: placement.agentId, maxInstances: placement.maxInstances })
    }
    if (entries.length > 0) {
      groups.push({ id: team.id, name: team.name, entries })
    }
  }

  const unplaced = props.agents.filter((agent) => !placed.has(agent))
  if (unplaced.length > 0) {
    groups.push({
      id: 'sem-time',
      name: t('teammap.noTeam'),
      entries: unplaced.map((agent) => ({ agent, maxInstances: 1 })),
    })
  }

  return groups
})

function stateOf(runs: readonly AgentRun[]): AgentState {
  const states = runs.map((run) => feed.activity[projectAgentKey(run.projectId, run.instanceId)] ?? 'idle')
  return STATE_PRIORITY.find((state) => states.includes(state)) ?? 'idle'
}

// Pausado só vale sem execução em andamento (o controle de pausa de hoje é por projeto).
function presence(agent: Agent, runs: readonly AgentRun[]) {
  return presenceOf(stateOf(runs), runs.length === 0 && control.isPaused(agent))
}

function badgeOf(agent: Agent, runs: readonly AgentRun[]) {
  return runs.length === 0 && control.isPaused(agent) ? 'backlog' : BADGE_BY_STATE[stateOf(runs)]
}

function projectNames(runs: readonly AgentRun[]): string[] {
  return [...new Set(runs.map((run) => run.projectName))]
}

function runSummary(run: AgentRun): string {
  return run.itemId === null ? run.projectName : `${run.projectName} · ${run.itemId}${run.itemTitle ? ` ${run.itemTitle}` : ''}`
}

function runInstanceLabel(agent: Agent, run: AgentRun, totalRuns: number): string | null {
  if (run.instanceId !== agent) {
    const suffix = run.instanceId.startsWith(`${agent}:`) ? run.instanceId.slice(agent.length + 1) : run.instanceId
    return `#${suffix}`
  }
  return totalRuns > 1 ? '#1' : null
}

function runStepLabel(run: AgentRun): string | undefined {
  return feed.stepLabelOf(run.instanceId, run.projectId)
}
</script>

<template>
  <section v-if="agents.length > 0" class="flex flex-col gap-3">
    <h3 class="text-label font-medium text-muted">{{ ACTIVITY_COPY.title }}</h3>
    <div v-for="group in teamGroups" :key="group.id" class="flex flex-col gap-2">
      <div v-if="group.name" class="flex items-center gap-2">
        <span class="text-small font-semibold uppercase tracking-wider text-muted">{{ group.name }}</span>
        <span class="h-px flex-1 bg-line" aria-hidden="true" />
      </div>
      <ul class="relative m-0 flex list-none flex-col gap-4 py-1 pl-8">
        <UiHandDivider class="absolute inset-y-0 left-2 h-full" />
        <li v-for="{ agent, maxInstances } in group.entries" :key="agent" class="relative flex min-w-0 flex-col gap-1.5">
          <span :class="MARKER_CLASSES" aria-hidden="true">
            <UiHandLine variant="circle" :class="MARKER_CIRCLE_CLASSES" />
            <span class="size-1.5 rounded-full" :class="presence(agent, activity.runsOf(agent)).dot" />
          </span>
          <div class="flex min-w-0 items-center gap-2">
            <AgentPortrait :who="agent" :size="PORTRAIT_SIZE" live animated />
            <span class="min-w-0 truncate text-control font-semibold text-ink">{{ roster.nameOf(agent) }}</span>
            <span
              v-if="maxInstances > 1"
              class="shrink-0 rounded-full bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted"
              :title="t('teammap.maxInstancesTitle', { count: maxInstances })"
              data-testid="agent-max-instances"
            >
              ×{{ maxInstances }} inst.
            </span>
            <span class="ml-auto shrink-0">
              <UiBadge :status="badgeOf(agent, activity.runsOf(agent))" :label="presence(agent, activity.runsOf(agent)).label" />
            </span>
          </div>
          <template v-if="activity.runsOf(agent).length > 0">
            <p v-if="activity.runsOf(agent).length > 1" class="text-small text-muted">
              {{ ACTIVITY_COPY.copies(activity.runsOf(agent).length) }}
            </p>
            <p class="truncate text-small text-muted" :title="projectNames(activity.runsOf(agent)).join(', ')">
              {{ ACTIVITY_COPY.projects }}: {{ projectNames(activity.runsOf(agent)).join(', ') }}
            </p>
            <ul class="m-0 flex list-none flex-col gap-1 p-0">
              <li
                v-for="run in activity.runsOf(agent)"
                :key="run.instanceId + run.projectId"
                class="flex min-w-0 flex-col"
              >
                <span class="flex min-w-0 items-center gap-1.5 text-small text-ink" :title="runSummary(run)">
                  <span
                    v-if="runInstanceLabel(agent, run, activity.runsOf(agent).length)"
                    class="shrink-0 rounded-sm bg-surface-2 px-1 font-mono text-tiny font-semibold text-muted"
                  >
                    {{ runInstanceLabel(agent, run, activity.runsOf(agent).length) }}
                  </span>
                  <span class="min-w-0 truncate">{{ runSummary(run) }}</span>
                </span>
                <span
                  v-if="runStepLabel(run)"
                  class="truncate text-tiny text-muted"
                  :title="runStepLabel(run)"
                  data-testid="teammap-step-label"
                >
                  {{ runStepLabel(run) }}
                </span>
              </li>
            </ul>
          </template>
          <p
            v-else-if="feed.stepLabelOf(agent)"
            class="truncate text-tiny text-muted"
            :title="feed.stepLabelOf(agent)"
            data-testid="teammap-step-label"
          >
            {{ feed.stepLabelOf(agent) }}
          </p>
        </li>
      </ul>
    </div>
  </section>
</template>
