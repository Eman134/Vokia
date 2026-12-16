import type { ContextGraphEdge, ContextGraphNode, ContextGraphNodeKind } from '../learningApi'

export const STALE_DASH = '4 3'

export const KIND_COLOR: Record<ContextGraphNodeKind, string> = {
  decision: 'var(--color-mark-pink)',
  keyword: 'var(--color-mark-blue)',
  memory: 'var(--color-mark-green)',
  card: 'var(--color-mark-yellow)',
  file: 'var(--color-accent-soft)',
  artifact: 'var(--color-warn-soft)',
  cluster: 'var(--color-surface-2)',
}

type EdgeKind = ContextGraphEdge['kind']

const EDGE_STROKE: Partial<Record<EdgeKind, string>> = {
  conflict_risk: 'var(--color-warn)',
  touches_file: 'var(--color-ok)',
  about_card: 'var(--color-ok)',
  artifact_link: 'var(--color-ok)',
  has_keyword: 'var(--color-accent)',
  superseded_by: 'var(--color-muted)',
  contradicts: 'var(--color-danger)',
}

const EDGE_DASH: Partial<Record<EdgeKind, string>> = { conflict_risk: '5 4', superseded_by: '2 4' }

export function edgeStroke(kind: EdgeKind): string {
  return EDGE_STROKE[kind] ?? 'var(--color-graphite)'
}

export function edgeDash(kind: EdgeKind): string | undefined {
  return EDGE_DASH[kind]
}

export function nodeColor(node: ContextGraphNode): string {
  return node.conflictRisk ? 'var(--color-warn-soft)' : KIND_COLOR[node.kind]
}
