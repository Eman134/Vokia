import type { Agent } from './events'

export function projectAgentKey(projectId: number, agent: Agent): string {
  return `${projectId}:${agent}`
}

export function splitProjectAgentKey(key: string): { projectId: number; agent: Agent } {
  const separator = key.indexOf(':')
  return { projectId: Number(key.slice(0, separator)), agent: key.slice(separator + 1) }
}
