import { computed, ref, watch, type ComputedRef, type Ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import { ALL_STATES, groupEntries, type ArtifactGroup, matchesQuery, matchesState, type StateFilter } from '../artifactBrowse'
import { stateFilterOptions } from '../artifactsCopy'
import { DEFAULT_VIEW, readView, writeView, type ArtifactsView } from '../artifactsView'
import { documentSectionId, FILES_SECTION, isFileDocument } from './documentSection'
import { ALL_GROUPS_FILTER, inGroupFilter } from './artifactGroupFilter'
import type { CatalogEntry } from './catalogEntry'

const CLOSED_GROUP = 'concluidos'
const DOCUMENTS_GROUP = 'documentos'

interface BrowseSource {
  catalog: ComputedRef<CatalogEntry[]>
  inTab: (entry: CatalogEntry) => boolean
  groupFilter: Ref<string>
}

// Os documentos se separam primeiro por tipo (protótipo, especificação...), cada tipo numa seção própria.
function splitDocumentsByKind(groups: ArtifactGroup<CatalogEntry>[]): ArtifactGroup<CatalogEntry>[] {
  return groups.flatMap((group) => {
    if (group.id !== DOCUMENTS_GROUP) return [group]
    const byKind = new Map<ArtifactGroup<CatalogEntry>['id'], CatalogEntry[]>()
    for (const entry of group.entries) {
      const key = entry.document && isFileDocument(entry.document) ? FILES_SECTION : documentSectionId(entry.document?.kind ?? DOCUMENTS_GROUP)
      byKind.set(key, [...(byKind.get(key) ?? []), entry])
    }
    return [...byKind].map(([key, entries]) => ({ id: key, entries }))
  })
}

// Busca, estado, visualização e recolhido valem por projeto e sobrevivem a sair e voltar da página.
export function useArtifactBrowse({ catalog, inTab, groupFilter }: BrowseSource) {
  const projects = useProjects()
  const view = ref<ArtifactsView>({ ...DEFAULT_VIEW })
  const showArchived = ref(false)

  watch(
    () => projects.selected?.id,
    (projectId) => (view.value = projectId === undefined ? { ...DEFAULT_VIEW } : readView(projectId)),
    { immediate: true },
  )
  watch(
    view,
    (next) => {
      const projectId = projects.selected?.id
      if (projectId !== undefined) writeView(projectId, next)
    },
    { deep: true },
  )

  const visible = (entry: CatalogEntry) =>
    inTab(entry) && inGroupFilter(entry, groupFilter.value) && matchesQuery(entry, view.value.query) && matchesState(entry, view.value.state)
  const groups = computed(() => splitDocumentsByKind(groupEntries(catalog.value.filter((entry) => !entry.archivedAt && visible(entry)))))
  const archivedEntries = computed(() => catalog.value.filter((entry) => Boolean(entry.archivedAt) && visible(entry)))
  const filtering = computed(() => view.value.query.trim() !== '' || view.value.state !== ALL_STATES || groupFilter.value !== ALL_GROUPS_FILTER)
  const showGroupTitles = computed(() => groups.value.length > 1 || groups.value[0]?.id === CLOSED_GROUP)
  const stateOptions = computed(() => stateFilterOptions())
  const stateModel = computed({
    get: (): StateFilter => view.value.state,
    set: (value) => {
      view.value.state = stateOptions.value.find((option) => option.value === value)?.value ?? ALL_STATES
    },
  })

  const isCollapsible = (id: string) => id === CLOSED_GROUP

  // Com busca ou filtro ativo, o grupo recolhido abre à força: um resultado escondido pareceria "nada encontrado".
  function groupOpen(id: string): boolean {
    return !isCollapsible(id) || filtering.value || view.value.doneOpen
  }

  function clearFilters(): void {
    view.value.query = ''
    view.value.state = ALL_STATES
    groupFilter.value = ALL_GROUPS_FILTER
  }

  return { view, showArchived, groups, archivedEntries, filtering, showGroupTitles, stateOptions, stateModel, isCollapsible, groupOpen, clearFilters }
}
