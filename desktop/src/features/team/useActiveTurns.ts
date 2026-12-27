import { computed } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { speakingTurns, type PendingEphemeralTurn } from '../workHub/ephemeral/ephemeralTurnState'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import { activeToolSummary } from './activitySummary'
import { dedupeActiveAgents, pickPrimaryStepLabel, type ActiveTurn } from './activeTurnsModel'
import { STATE_LABELS } from './agentStateStyle'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'

// Fonte única de turnos em andamento (projetos + threads livres) para ActionBar, GlobalStatus e painéis.
export const useActiveTurns = defineStore('activeTurns', () => {
  const feed = useFeed()
  const roster = useRoster()
  const backlog = useBacklog()
  const projects = useProjects()
  const ephemeral = useEphemeral()

  function cardTitleOf(id: string): string | undefined {
    return backlog.items.find((item) => item.id === id)?.title
  }

  function projectStepFor(agentId: string, projectId: number): Pick<ActiveTurn, 'stepLabel' | 'stepIcon'> {
    if (projectId === projects.selected?.id) {
      if (feed.stateOf(agentId) === 'waiting') {
        return { stepLabel: feed.waitingLabel(agentId) ?? feed.stepLabelOf(agentId, projectId) ?? null }
      }
      const tool = activeToolSummary(
        feed.liveActivityOf(agentId),
        cardTitleOf,
        (id) => roster.nameOf(id),
      )
      if (tool?.label) return { stepLabel: tool.label, stepIcon: tool.icon }
    }
    return { stepLabel: feed.stepLabelOf(agentId, projectId) ?? null }
  }

  function roomTurn(roomId: string, turn: PendingEphemeralTurn): ActiveTurn {
    const waiting = feed.waitsPermission(roomId, turn)
    const tool = activeToolSummary(turn.activity, cardTitleOf, (id) => roster.nameOf(id))
    const step =
      tool?.label ??
      turn.activity?.currentStepLabel?.trim() ??
      (turn.phase === 'sending' ? t('workHub.agentSending') : t('workHub.agentResponding'))
    return {
      key: `room:${roomId}:${turn.targetAgentId}`,
      kind: 'ephemeral',
      agentId: turn.targetAgentId,
      agentName: roster.nameOf(turn.targetAgentId) || turn.targetAgentName || turn.targetAgentId,
      projectId: ephemeral.rooms.find((entry) => entry.id === roomId)?.projectId ?? null,
      itemId: null,
      channelId: null,
      roomId,
      stepLabel: waiting ? STATE_LABELS.waiting : step,
      stepIcon: waiting ? null : tool?.icon,
      state: waiting ? 'waiting' : turn.phase === 'sending' ? 'sending' : 'thinking',
    }
  }

  const turns = computed<ActiveTurn[]>(() => {
    const projectTurns: ActiveTurn[] = feed.running.map(({ projectId, agent, state, itemId, channelId }) => {
      const step = projectStepFor(agent, projectId)
      return {
        key: `${projectId}:${agent}`,
        kind: 'project',
        agentId: agent,
        agentName: roster.nameOf(agent) || agent,
        projectId,
        itemId: itemId ?? null,
        channelId: channelId ?? null,
        roomId: null,
        stepLabel: step.stepLabel ?? STATE_LABELS[state],
        stepIcon: step.stepIcon,
        state: state === 'waiting' ? 'waiting' : state === 'sending' ? 'sending' : 'thinking',
      }
    })

    const ephemeralTurns = Object.entries(ephemeral.pendingByRoom).flatMap(([roomId, pending]) =>
      speakingTurns(pending).map((turn) => roomTurn(roomId, turn)),
    )

    return [...projectTurns, ...ephemeralTurns]
  })

  const agents = computed(() => dedupeActiveAgents(turns.value, (id) => roster.profileOf(id)))
  const primaryStepLabel = computed(() => pickPrimaryStepLabel(turns.value))
  const count = computed(() => turns.value.length)

  return {
    turns,
    agents,
    primaryStepLabel,
    count,
  }
})
