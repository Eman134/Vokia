import { buildAgentChildrenTree, type ChildTreeRow } from './agentChildrenTree'
import type { Agent, AgentChildNode, ToolActivity, TurnActivity } from './events'

export interface BackgroundCommand {
  callId: string
  text: string
}

export interface BackgroundJob {
  agent: Agent
  commands: BackgroundCommand[]
  processes: ChildTreeRow[]
}

function commandText(tool: ToolActivity): string {
  if (tool.detail?.kind === 'command' && tool.detail.command.trim()) return tool.detail.command.trim()
  return tool.target.trim() || tool.name
}

export function buildBackgroundJobs(
  agents: readonly Agent[],
  activityOf: (agent: Agent) => TurnActivity | undefined,
  childrenOf: (agent: Agent) => readonly AgentChildNode[],
): BackgroundJob[] {
  return agents
    .map((agent) => ({
      agent,
      commands: (activityOf(agent)?.tools ?? [])
        .filter((tool) => tool.category === 'command' && tool.status === 'running')
        .map((tool) => ({ callId: tool.callId, text: commandText(tool) })),
      processes: buildAgentChildrenTree(childrenOf(agent)),
    }))
    .filter((job) => job.commands.length > 0 || job.processes.length > 0)
}

export function backgroundJobCount(jobs: readonly BackgroundJob[]): number {
  return jobs.reduce((total, job) => total + job.commands.length + job.processes.length, 0)
}
