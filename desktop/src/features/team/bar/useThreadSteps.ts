import { computed, type ComputedRef } from 'vue'
import { stagesOf } from '../../artifacts/planProgress'
import { breakdownOf } from '../../backlog/planBreakdown'
import { parseProposal } from '../../backlog/planProposal'
import { useBacklog } from '../../backlog/useBacklog'
import { useItemPlan } from '../../backlog/useItemPlan'
import { parseEphemeralActivity } from '../../workHub/ephemeral/ephemeralTurnState'
import { useEphemeral } from '../../workHub/ephemeral/useEphemeral'
import { ENDED_PHASES, type TaskCardSnapshot } from '../taskCard/taskCardApi'
import { stageProgress, type StageProgress } from '../taskCard/taskRunView'
import { useTurnPlans } from '../useTurnPlans'

export interface ThreadStep {
  id: string
  title: string
  progress: StageProgress
}

export function useThreadSteps(
  card: () => TaskCardSnapshot | null | undefined,
  roomId: () => string | null | undefined,
): ComputedRef<ThreadStep[]> {
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const turnPlans = useTurnPlans()
  const ephemeral = useEphemeral()

  function cardSteps(current: TaskCardSnapshot, itemId: string): ThreadStep[] {
    const live = !ENDED_PHASES.has(current.phase)
    if (current.stages.length > 0) {
      const mapped: ThreadStep[] = current.stages.map((stage) => ({
        id: stage.id,
        title: stage.title,
        progress: stageProgress(stage),
      }))
      if (live && !mapped.some((s) => s.progress === 'running' || s.progress === 'waiting')) {
        const firstOpen = mapped.find((s) => s.progress === 'pending')
        if (firstOpen) firstOpen.progress = 'running'
      }
      return mapped
    }
    for (const activeAgent of current.active) {
      const planEntry = turnPlans.livePlanOf(activeAgent.agent, itemId)
      if (planEntry && planEntry.plan.steps.length > 0) {
        return planEntry.plan.steps.map((step) => ({
          id: step.id,
          title: step.status === 'in_progress' && step.activeText ? step.activeText : step.text,
          progress:
            step.status === 'completed'
              ? 'done'
              : step.status === 'in_progress'
                ? 'running'
                : 'pending',
        }))
      }
    }
    const item = backlog.items.find((entry) => entry.id === itemId)
    if (!item) return []
    const plan = itemPlan.planOf(itemId)
    if (plan.proposal) {
      const parsed = parseProposal(plan.proposal)
      const breakdown = breakdownOf(item, parsed, stagesOf(backlog.items, itemId))
      if (breakdown.steps.length > 0) {
        return breakdown.steps.map((step) => ({
          id: step.id,
          title: step.title,
          progress:
            step.status === 'concluído'
              ? 'done'
              : step.status === 'em revisão'
                ? 'review'
                : step.status === 'em andamento'
                  ? 'running'
                  : 'pending',
        }))
      }
    }
    const mapped: ThreadStep[] = (item.criteria ?? []).map((c) => ({
      id: c.id,
      title: c.text,
      progress: c.done ? 'done' : 'pending',
    }))
    if (live) {
      const firstOpen = mapped.find((s) => s.progress === 'pending')
      if (firstOpen) firstOpen.progress = 'running'
    }
    return mapped
  }

  function roomSteps(room: string): ThreadStep[] {
    const livePlan = ephemeral.pendingOf(room)?.activity?.plan
    if (livePlan && livePlan.steps.length > 0) {
      return livePlan.steps.map((step) => ({
        id: step.id,
        title: step.status === 'in_progress' && step.activeText ? step.activeText : step.text,
        progress:
          step.status === 'completed'
            ? 'done'
            : step.status === 'in_progress'
              ? 'running'
              : 'pending',
      }))
    }
    const roomMsgs = ephemeral.messagesByRoom[room] ?? []
    for (let i = roomMsgs.length - 1; i >= 0; i -= 1) {
      const parsed = parseEphemeralActivity(roomMsgs[i].activity)
      if (parsed?.plan && parsed.plan.steps.length > 0) {
        return parsed.plan.steps.map((step) => ({
          id: step.id,
          title: step.text,
          progress:
            step.status === 'completed'
              ? 'done'
              : step.status === 'in_progress'
                ? 'running'
                : 'pending',
        }))
      }
    }
    return []
  }

  return computed<ThreadStep[]>(() => {
    const current = card()
    const itemId = current?.execution.itemId
    if (current && itemId) return cardSteps(current, itemId)
    const room = roomId()
    return room ? roomSteps(room) : []
  })
}
