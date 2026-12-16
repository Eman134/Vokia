import type { SearchGroup, SearchKind } from '../searchApi'
import { mapBackendHits, type HitContext } from './backendHits'
import { GROUP_LABELS, type PaletteGroup, type PaletteGroupId, type PaletteItem, type SearchFilterChip } from './paletteTypes'

export interface GroupInput {
  chip: SearchFilterChip
  hasQuery: boolean
  recents: PaletteItem[]
  actions: () => PaletteItem[]
  localProjects: () => PaletteItem[]
  localAgents: () => PaletteItem[]
  backend: readonly SearchGroup[]
  hits: HitContext
}

// Como cada grupo vindo do banco soma o total: o do banco, ou o maior entre ele e o que a tela já mostra.
type TotalRule = 'backend' | 'atLeastShown'

interface BackendSource {
  id: Exclude<PaletteGroupId, 'recent' | 'actions' | 'artifacts'>
  kind: SearchKind
  total: TotalRule
  local?: (input: GroupInput) => PaletteItem[]
}

const BACKEND_SOURCES: readonly BackendSource[] = [
  { id: 'projects', kind: 'projects', total: 'atLeastShown', local: (input) => input.localProjects() },
  { id: 'agents', kind: 'agents', total: 'atLeastShown', local: (input) => input.localAgents() },
  { id: 'cards', kind: 'cards', total: 'backend' },
  { id: 'memories', kind: 'memories', total: 'atLeastShown' },
  { id: 'messages', kind: 'messages', total: 'backend' },
]
const ARTIFACTS_POSITION = 3

export function mergeUnique(primary: readonly PaletteItem[], secondary: readonly PaletteItem[]): PaletteItem[] {
  const seen = new Set(primary.map((item) => item.key))
  return [...primary, ...secondary.filter((item) => !seen.has(item.key) && seen.add(item.key))]
}

function shows(chip: SearchFilterChip, id: PaletteGroupId): boolean {
  return chip === 'all' || chip === id
}

function backendGroup(source: BackendSource, input: GroupInput, byKind: Map<SearchKind, SearchGroup>): PaletteGroup | null {
  const backend = byKind.get(source.kind)
  const items = mergeUnique(mapBackendHits(backend?.hits, input.hits), source.local?.(input) ?? [])
  if (items.length === 0) return null
  const total = source.total === 'backend' ? (backend?.total ?? items.length) : Math.max(items.length, backend?.total ?? 0)
  return { id: source.id, label: GROUP_LABELS[source.id], items, total, nextCursor: backend?.nextCursor, backendKind: source.kind }
}

// Planos e documentos dividem o grupo "artefatos"; "ver mais" segue o tipo que ainda tem página.
function artifactsGroup(input: GroupInput, byKind: Map<SearchKind, SearchGroup>): PaletteGroup | null {
  const plans = byKind.get('plans')
  const docs = byKind.get('artifacts')
  const items = mergeUnique(mapBackendHits(plans?.hits, input.hits), mapBackendHits(docs?.hits, input.hits))
  if (items.length === 0) return null
  return {
    id: 'artifacts',
    label: GROUP_LABELS.artifacts,
    items,
    total: (plans?.total ?? 0) + (docs?.total ?? 0),
    nextCursor: docs?.nextCursor ?? plans?.nextCursor,
    backendKind: docs?.nextCursor ? 'artifacts' : 'plans',
  }
}

function leadingGroups(input: GroupInput): PaletteGroup[] {
  const out: PaletteGroup[] = []
  if (!input.hasQuery && input.chip === 'all' && input.recents.length > 0) {
    out.push({ id: 'recent', label: GROUP_LABELS.recent, items: input.recents, total: input.recents.length })
  }
  if (shows(input.chip, 'actions')) {
    const items = input.actions()
    if (items.length > 0) out.push({ id: 'actions', label: GROUP_LABELS.actions, items, total: items.length })
  }
  return out
}

export function buildPaletteGroups(input: GroupInput): PaletteGroup[] {
  const byKind = new Map(input.backend.map((group) => [group.kind, group] as const))
  const resultGroups: (PaletteGroup | null)[] = BACKEND_SOURCES.map((source) => (shows(input.chip, source.id) ? backendGroup(source, input, byKind) : null))
  resultGroups.splice(ARTIFACTS_POSITION, 0, shows(input.chip, 'artifacts') ? artifactsGroup(input, byKind) : null)
  return [...leadingGroups(input), ...resultGroups.filter((group): group is PaletteGroup => group !== null)]
}
