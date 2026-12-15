import type { AgentBreakdown } from '../usageAnalyticsApi'

export const PIE_RADIUS = 72
const PIE_CIRCUMFERENCE = 2 * Math.PI * PIE_RADIUS
const PIE_COLORS = [
  'var(--color-project-blue)',
  'var(--color-project-emerald)',
  'var(--color-project-amber)',
  'var(--color-project-purple)',
  'var(--color-project-pink)',
  'var(--color-project-cyan)',
  'var(--color-project-crimson)',
  'var(--color-project-lime)',
] as const

export interface AgentPieSlice {
  agentId: string
  name: string
  tokens: number
  percent: number
  color: string
  dashArray: string
  dashOffset: number
}

// Cada fatia é um arco do mesmo círculo: o tracejado desenha o arco e o deslocamento o posiciona.
export function buildAgentPieSlices(rows: readonly AgentBreakdown[], nameOf: (id: string) => string): AgentPieSlice[] {
  const withTokens = rows.filter((row) => row.totalTokens > 0)
  const total = withTokens.reduce((sum, row) => sum + row.totalTokens, 0)
  if (total <= 0) return []
  let offset = 0
  return withTokens.map((row, index) => {
    const ratio = row.totalTokens / total
    const length = ratio * PIE_CIRCUMFERENCE
    const slice: AgentPieSlice = {
      agentId: row.agentId,
      name: nameOf(row.agentId),
      tokens: row.totalTokens,
      percent: ratio * 100,
      color: PIE_COLORS[index % PIE_COLORS.length]!,
      dashArray: `${length} ${PIE_CIRCUMFERENCE}`,
      dashOffset: -offset,
    }
    offset += length
    return slice
  })
}
