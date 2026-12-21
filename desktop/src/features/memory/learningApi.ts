import { invoke } from '@tauri-apps/api/core'

export type SuggestionKind = 'memory' | 'skill'
export type SuggestionOperation = 'add' | 'update' | 'forget' | 'create'
export type SuggestionStatus = 'pending' | 'applied' | 'dismissed'
export type SkillScope = 'project' | 'global'
export const MEMORY_CATEGORIES = ['decision', 'architecture', 'convention', 'domain', 'pitfall', 'preference'] as const
export type MemoryCategory = (typeof MEMORY_CATEGORIES)[number]
export type MemoryOriginType = 'manual' | 'pinned' | 'review' | 'auto'

export interface LearningSuggestion {
  id: string
  projectId: number
  kind: SuggestionKind
  operation: SuggestionOperation
  status: SuggestionStatus
  targetMemoryId?: string
  skillSlug?: string
  skillScope: SkillScope
  title: string
  content: string
  previousContent?: string
  rationale: string
  category?: MemoryCategory
  sourceAgent?: string
  sourceCardId?: string
  providerId?: string
  model?: string
  createdAt: number
  updatedAt: number
  resolvedAt?: number
}

export interface ContextUsage {
  sentCount: number
  lastSentAt?: number
}

export interface ProjectMemory {
  id: string
  projectId: number
  fact: string
  source: string
  originType: MemoryOriginType
  pinned: boolean
  author?: string
  validFrom?: number
  validUntil?: number
  supersededBy?: string
  wing?: string
  room?: string
  category: MemoryCategory
  usage: ContextUsage
  createdAt: number
  updatedAt: number
}

export interface ReviewOutcome {
  status: string
  createdSuggestions: number
  autoApplied: number
  providerId?: string
  model?: string
}

export type ContextGraphNodeKind = 'memory' | 'decision' | 'keyword' | 'card' | 'file' | 'artifact' | 'cluster'
export type ContextGraphEdgeKind =
  | 'task_path'
  | 'conflict_risk'
  | 'artifact_link'
  | 'touches_file'
  | 'about_card'
  | 'superseded_by'
  | 'has_keyword'
  | 'depends_on'
  | 'part_of'
  | 'contradicts'
  | 'decided_for'
export type ContextGraphOptimizationKind = 'conflict' | 'context' | 'artifact' | 'order'

export interface ContextGraphNode {
  id: string
  kind: ContextGraphNodeKind
  label: string
  subtitle?: string
  path?: string
  status?: string
  artifactKind?: string
  cardId?: string
  agents: string[]
  cardIds: string[]
  conflictRisk: boolean
  wing?: string
  room?: string
  superseded?: boolean
}

export interface ContextGraphEdge {
  id: string
  source: string
  target: string
  kind: ContextGraphEdgeKind
  label?: string
}

export interface ContextGraphOptimization {
  id: string
  kind: ContextGraphOptimizationKind
  badge: string
  message: string
  files: string[]
  cardIds: string[]
}

export interface CompactedGroup {
  id: string
  kind: string
  members: ContextGraphNode[]
}

export interface GraphCompaction {
  groups: CompactedGroup[]
  beforeNodes: number
  afterNodes: number
}

export type EvidenceStatus = 'current' | 'changed' | 'missing'

export interface MemoryEvidenceReport {
  memoryId: string
  path: string
  status: EvidenceStatus
}

export interface ContextGraph {
  projectId: number
  nodes: ContextGraphNode[]
  edges: ContextGraphEdge[]
  optimizations: ContextGraphOptimization[]
  compaction?: GraphCompaction
  evidence?: MemoryEvidenceReport[]
}

export function staleEvidenceByNode(
  reports: readonly MemoryEvidenceReport[] | undefined,
): Map<string, MemoryEvidenceReport[]> {
  const byNode = new Map<string, MemoryEvidenceReport[]>()
  for (const report of reports ?? []) {
    if (report.status === 'current') continue
    const nodeId = `memory:${report.memoryId}`
    byNode.set(nodeId, [...(byNode.get(nodeId) ?? []), report])
  }
  return byNode
}

const MANUAL_MEMORY_SOURCE = 'manual'

export function listLearningSuggestions(
  projectId?: number,
  status?: SuggestionStatus,
): Promise<LearningSuggestion[]> {
  return invoke<LearningSuggestion[]>('list_learning_suggestions', {
    args: { projectId, status },
  })
}

export function applyLearningSuggestion(
  id: string,
  scope?: SkillScope,
): Promise<LearningSuggestion> {
  return invoke<LearningSuggestion>('apply_learning_suggestion', {
    args: { id, scope },
  })
}

export function dismissLearningSuggestion(id: string): Promise<LearningSuggestion> {
  return invoke<LearningSuggestion>('dismiss_learning_suggestion', {
    args: { id },
  })
}

export function runMemoryReview(projectId: number): Promise<ReviewOutcome> {
  return invoke<ReviewOutcome>('run_memory_review', {
    args: { projectId, trigger: 'manual' },
  })
}

export function listProjectMemories(projectId: number): Promise<ProjectMemory[]> {
  return invoke<ProjectMemory[]>('list_project_memories', {
    args: { projectId },
  })
}

export function saveProjectMemory(
  projectId: number,
  fact: string,
  category?: MemoryCategory,
): Promise<ProjectMemory> {
  return invoke<ProjectMemory>('save_project_memory', {
    args: { projectId, fact, source: MANUAL_MEMORY_SOURCE, category },
  })
}

export function forgetProjectMemory(projectId: number, memoryId: string): Promise<boolean> {
  return invoke<boolean>('forget_project_memory', {
    args: { projectId, memoryId },
  })
}

export interface MemoryGraphQueryResult {
  memories: ProjectMemory[]
  decisions: string[]
  keywords: string[]
  compactContext: string
  nodes: ContextGraphNode[]
  edges: ContextGraphEdge[]
  optimizations: ContextGraphOptimization[]
  compaction?: GraphCompaction
  evidence: MemoryEvidenceReport[]
}

export function getContextGraph(projectId: number, compact = false): Promise<ContextGraph> {
  return invoke<ContextGraph>('get_context_graph', {
    args: { projectId, compact },
  })
}

export function memoryGraphQuery(
  projectId: number,
  query: string,
  limit = 20,
  compact = false,
): Promise<MemoryGraphQueryResult> {
  return invoke<MemoryGraphQueryResult>('memory_graph_query', {
    args: { projectId, query, limit, compact },
  })
}

export function memoryGraphSave(args: {
  projectId: number
  fact: string
  category?: string
  keywords?: string[]
  files?: string[]
  cardId?: string
  author?: string
}): Promise<ProjectMemory> {
  return invoke<ProjectMemory>('memory_graph_save', { args })
}

export interface ScanProjectGraphOutcome {
  status: string
  projectId: number
  createdMemories: number
  linkedFiles: number
  truncated: boolean
  scanLimitReached: boolean
  summary: string
}

export function scanProjectGraph(projectId: number): Promise<ScanProjectGraphOutcome> {
  return invoke<ScanProjectGraphOutcome>('scan_project_graph', { projectId })
}
