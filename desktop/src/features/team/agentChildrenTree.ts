import type { AgentChildNode } from './events'
import { presenceOf } from './agentStateStyle'

export interface ChildTreeRow {
  node: AgentChildNode
  depth: number
  isLast: boolean
  presence: { label: string; dot: string }
}

const MAX_TREE_DEPTH = 4

export function buildAgentChildrenTree(raw: readonly AgentChildNode[]): ChildTreeRow[] {
  if (raw.length === 0) return []
  const byPid = new Map<number, AgentChildNode>()
  for (const node of raw) {
    if (node.pid !== undefined) {
      byPid.set(node.pid, node)
    }
  }
  const depthOf = (node: AgentChildNode): number => {
    if (node.kind === 'session' || node.parentPid === undefined) return 0
    let depth = 0
    let curr: AgentChildNode | undefined = node
    const seen = new Set<number>()
    while (curr?.parentPid !== undefined && byPid.has(curr.parentPid) && !seen.has(curr.parentPid)) {
      seen.add(curr.parentPid)
      depth += 1
      curr = byPid.get(curr.parentPid)
    }
    return Math.min(depth, MAX_TREE_DEPTH)
  }
  return raw.map((node, index) => ({
    node,
    depth: depthOf(node),
    isLast: index === raw.length - 1,
    presence: presenceOf(node.state, false),
  }))
}
