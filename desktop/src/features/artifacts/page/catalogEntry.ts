import type { BacklogItem, BacklogState } from '../../backlog/backlogTypes'
import type { ParsedProposal } from '../../backlog/planProposal'
import type { ArtifactSummary } from '../artifactApi'
import type { BrowsableArtifact } from '../artifactBrowse'

export const PLAN_SOURCE = 'plano'
export const DOCUMENT_SOURCE = 'documento'

export interface PlanView {
  item: BacklogItem
  proposal: ParsedProposal
  state: BacklogState
  stages: BacklogItem[]
}

// Planos e documentos numa lista só, para busca, filtro e agrupamento comuns.
export interface CatalogEntry extends BrowsableArtifact {
  plan?: PlanView
  document?: ArtifactSummary
  archivedAt?: number | null
}

export interface OpenedArtifact {
  source: typeof PLAN_SOURCE | typeof DOCUMENT_SOURCE
  id: string
}
