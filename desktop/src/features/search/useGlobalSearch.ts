import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useNavigation } from '../../shell/useNavigation'
import { useRail } from '../../shell/useRail'
import { useProjects } from '../projects/useProjects'
import { useRoster } from '../team/useRoster'
import { buildActionCatalog } from './palette/actionCatalog'
import { localAgentItems, localProjectItems } from './palette/localItems'
import { buildPaletteGroups } from './palette/paletteGroups'
import { usePaletteTargets } from './palette/paletteTargets'
import { type PaletteGroup, type PaletteItem, type SearchFilterChip } from './palette/paletteTypes'
import { backendKindsForChip, matchesTokens, parseQueryPrefix, tokenize } from './palette/queryMatching'
import { readRecents, recentItems, withRecent } from './palette/recentSearches'
import { globalSearch, type SearchGroup, type SearchKind } from './searchApi'

export { FILTER_CHIPS, GROUP_LABELS } from './palette/paletteTypes'
export type { FilterChipOption, PaletteGroup, PaletteGroupId, PaletteItem, PaletteItemTarget, SearchFilterChip } from './palette/paletteTypes'

const DEBOUNCE_MS = 120
const DEFAULT_GROUP_LIMIT = 20
const ACTIONS_WITHOUT_QUERY = 6

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause)
}

export const useGlobalSearch = defineStore('global-search', () => {
  const isOpen = ref(false)
  const query = ref('')
  const selectedChip = ref<SearchFilterChip>('all')
  const currentProjectOnly = ref(false)
  const loading = ref(false)
  const error = ref<string | null>(null)
  const backendGroups = ref<SearchGroup[]>([])
  const recents = ref(readRecents())

  const navigation = useNavigation()
  const rail = useRail()
  const projects = useProjects()
  const roster = useRoster()
  const targets = usePaletteTargets()

  let debounceTimer: ReturnType<typeof setTimeout> | null = null
  // Cada busca leva um número; resposta de uma busca já superada é descartada.
  let requestSeq = 0

  const parsed = computed(() => parseQueryPrefix(query.value))
  const effectiveChip = computed<SearchFilterChip>(() => parsed.value.prefixChip ?? selectedChip.value)
  const effectiveTerm = computed(() => parsed.value.term)
  const effectiveTokens = computed(() => tokenize(effectiveTerm.value))
  const hasQuery = computed(() => effectiveTerm.value.length > 0)
  const scopeProjectId = () => (currentProjectOnly.value ? (projects.selected?.id ?? null) : null)

  const actionCatalog = computed(() => buildActionCatalog({ page: navigation.page, projects, railExpanded: rail.expanded }))

  function filterActions(): PaletteItem[] {
    if (!hasQuery.value) return effectiveChip.value === 'actions' ? actionCatalog.value : actionCatalog.value.slice(0, ACTIONS_WITHOUT_QUERY)
    return actionCatalog.value.filter((item) => matchesTokens(`${item.title} ${item.subtitle ?? ''} ${item.keywords ?? ''}`, effectiveTokens.value))
  }

  function localProjects(): PaletteItem[] {
    const onlyId = currentProjectOnly.value ? projects.selected?.id : undefined
    const list = projects.projects.filter((project) => onlyId === undefined || project.id === onlyId)
    return localProjectItems(list, hasQuery.value ? effectiveTokens.value : null)
  }

  function localAgents(): PaletteItem[] {
    if (!hasQuery.value && effectiveChip.value !== 'agents') return []
    return localAgentItems(roster.agents, effectiveTokens.value)
  }

  const groups = computed<PaletteGroup[]>(() =>
    buildPaletteGroups({
      chip: effectiveChip.value,
      hasQuery: hasQuery.value,
      recents: recentItems(recents.value),
      actions: filterActions,
      localProjects,
      localAgents,
      backend: backendGroups.value,
      hits: { selectedProjectId: projects.selected?.id ?? null, nameOf: roster.nameOf },
    }),
  )

  function cancelPending(): void {
    if (debounceTimer === null) return
    clearTimeout(debounceTimer)
    debounceTimer = null
  }

  function resetResults(): void {
    backendGroups.value = []
    loading.value = false
    error.value = null
  }

  async function runBackendSearch(seq: number): Promise<void> {
    loading.value = true
    error.value = null
    try {
      const response = await globalSearch({ query: effectiveTerm.value, projectId: scopeProjectId(), kinds: [...backendKindsForChip(effectiveChip.value)], limit: DEFAULT_GROUP_LIMIT })
      if (seq === requestSeq) backendGroups.value = response.groups
    } catch (cause) {
      if (seq !== requestSeq) return
      error.value = errorText(cause)
      backendGroups.value = []
    } finally {
      if (seq === requestSeq) loading.value = false
    }
  }

  function scheduleBackendSearch(): void {
    cancelPending()
    const seq = (requestSeq += 1)
    if (!isOpen.value || !effectiveTerm.value || backendKindsForChip(effectiveChip.value).length === 0) {
      resetResults()
      return
    }
    debounceTimer = setTimeout(() => {
      debounceTimer = null
      void runBackendSearch(seq)
    }, DEBOUNCE_MS)
  }

  watch([isOpen, query, selectedChip, currentProjectOnly], scheduleBackendSearch)

  async function loadMore(kind: SearchKind): Promise<void> {
    const existing = backendGroups.value.find((group) => group.kind === kind)
    if (!existing?.nextCursor || !effectiveTerm.value) return
    const seq = requestSeq
    try {
      const response = await globalSearch({ query: effectiveTerm.value, projectId: scopeProjectId(), kinds: [kind], limit: DEFAULT_GROUP_LIMIT, cursor: existing.nextCursor })
      const incoming = response.groups.find((group) => group.kind === kind)
      if (seq !== requestSeq || !incoming) return
      backendGroups.value = backendGroups.value.map((group) => (group.kind === kind ? { ...group, hits: [...group.hits, ...incoming.hits], nextCursor: incoming.nextCursor } : group))
    } catch (cause) {
      error.value = errorText(cause)
    }
  }

  // A paleta abre mesmo se elenco ou projetos falharem ao carregar: só faltam esses resultados locais.
  function openDialog(): void {
    isOpen.value = true
    error.value = null
    if (roster.agents.length === 0) void roster.load().catch(() => undefined)
    if (!projects.loaded) void projects.load().catch(() => undefined)
  }

  function closeDialog(): void {
    cancelPending()
    requestSeq += 1
    isOpen.value = false
    query.value = ''
    selectedChip.value = 'all'
    resetResults()
  }

  function toggle(): void {
    if (isOpen.value) closeDialog()
    else openDialog()
  }

  function selectChip(chip: SearchFilterChip): void {
    if (parsed.value.prefixChip !== null) query.value = parsed.value.term
    selectedChip.value = chip
  }

  async function execute(item: PaletteItem): Promise<void> {
    recents.value = withRecent(recents.value, item)
    closeDialog()
    await targets.open(item.target)
  }

  return { isOpen, query, selectedChip, effectiveChip, effectiveTerm, currentProjectOnly, loading, error, hasQuery, groups, openDialog, closeDialog, toggle, selectChip, loadMore, execute }
})
