import { markRaw, ref } from 'vue'
import { useConsole } from '../../console/useConsole'
import { useProjects } from '../../projects/useProjects'
import type { Agent, AgentChildNode, AgentState, TurnActivity, VokiaAgentActivity, VokiaAgentChildren, VokiaAgentState } from '../events'
import { projectAgentKey } from '../projectAgentKey'
import { useTurnPlans } from '../useTurnPlans'

function isEmptyTurnActivity(activity: TurnActivity): boolean {
  return (
    activity.tools.length === 0 &&
    !activity.partialText &&
    !activity.thinkingText &&
    !activity.userReply &&
    !activity.currentStepLabel
  )
}

// O que cada agente está fazendo agora (passo atual, subagentes) e em quais projetos ele está ocupado.
export function useLiveActivity() {
  const projects = useProjects()
  const liveActivity = ref<Record<string, TurnActivity>>({})
  const liveActivityItem = ref<Record<string, string | undefined>>({})
  const liveChildren = ref<Record<string, AgentChildNode[]>>({})
  const busyWhenAsked = ref<Record<string, string[]>>({})
  const activity = ref<Record<string, AgentState>>({})
  const lastProject = ref<Record<Agent, number | null>>({})

  function recordTurn(event: VokiaAgentActivity): void {
    const key = projectAgentKey(event.projectId, event.agent)
    if (isEmptyTurnActivity(event.activity)) {
      useConsole().resetTurn(event.projectId, event.agent)
    }
    liveActivity.value[key] = markRaw(event.activity)
    if (event.itemId !== undefined) liveActivityItem.value[key] = event.itemId
    else delete liveActivityItem.value[key]
  }

  function noteUserMessageDuringTurn(projectId: number | null, agent: Agent): void {
    if (projectId === null) return
    const key = projectAgentKey(projectId, agent)
    const running = (liveActivity.value[key]?.tools ?? [])
      .filter((tool) => tool.status === 'running')
      .map((tool) => tool.callId)
    if (running.length > 0) busyWhenAsked.value[key] = running
    else delete busyWhenAsked.value[key]
  }

  function waitsToReadMessage(agent: Agent, itemId?: string): boolean {
    const project = projects.selected
    if (project === null) return false
    const key = projectAgentKey(project.id, agent)
    if (itemId !== undefined && liveActivityItem.value[key] !== itemId) return false
    const asked = busyWhenAsked.value[key]
    const current = liveActivity.value[key]
    if (!asked?.length || current?.userReply) return false
    const running = new Set((current?.tools ?? []).filter((tool) => tool.status === 'running').map((tool) => tool.callId))
    return asked.some((callId) => running.has(callId))
  }

  function recordChildren(event: VokiaAgentChildren): void {
    const projectId = event.projectId ?? lastProject.value[event.agent] ?? null
    if (projectId === null) return
    const key = projectAgentKey(projectId, event.agent)
    if (event.children.length > 0) liveChildren.value[key] = markRaw(event.children)
    else delete liveChildren.value[key]
  }

  function drop(projectId: number, agent: Agent): void {
    const key = projectAgentKey(projectId, agent)
    delete liveActivity.value[key]
    delete liveActivityItem.value[key]
    delete liveChildren.value[key]
    delete busyWhenAsked.value[key]
  }

  function recordState({ agent, state, projectId }: VokiaAgentState): void {
    if (projectId === null) return
    lastProject.value[agent] = projectId
    activity.value[projectAgentKey(projectId, agent)] = state
    if (state !== 'idle') return
    drop(projectId, agent)
    useTurnPlans().markFinished(projectId, agent)
  }

  function childrenOf(agent: Agent): AgentChildNode[] {
    const project = projects.selected
    return project === null ? [] : (liveChildren.value[projectAgentKey(project.id, agent)] ?? [])
  }

  function liveActivityOf(agent: Agent, itemId?: string): TurnActivity | undefined {
    const project = projects.selected
    if (project === null) return undefined
    const key = projectAgentKey(project.id, agent)
    if (itemId !== undefined && liveActivityItem.value[key] !== itemId) return undefined
    return liveActivity.value[key]
  }

  function liveActivityFor(agent: Agent, projectId: number): TurnActivity | undefined {
    return liveActivity.value[projectAgentKey(projectId, agent)]
  }

  function stepLabelOf(agent: Agent, projectId?: number): string | undefined {
    const resolved = projectId ?? projects.selected?.id ?? lastProject.value[agent] ?? null
    if (resolved === null) return undefined
    return liveActivity.value[projectAgentKey(resolved, agent)]?.currentStepLabel?.trim() || undefined
  }

  function projectsOf(agent: Agent): number[] {
    return Object.entries(activity.value)
      .filter(([key, state]) => state !== 'idle' && key.endsWith(`:${agent}`))
      .map(([key]) => Number(key.split(':')[0]))
  }

  return {
    activity,
    lastProject,
    recordTurn,
    recordChildren,
    recordState,
    noteUserMessageDuringTurn,
    waitsToReadMessage,
    childrenOf,
    liveActivityOf,
    liveActivityFor,
    stepLabelOf,
    projectsOf,
  }
}

export type LiveActivity = ReturnType<typeof useLiveActivity>
