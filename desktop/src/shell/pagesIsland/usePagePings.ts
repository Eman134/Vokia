import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useProjects } from '../../features/projects/useProjects'
import { onEvent } from '../../features/team/eventRegistry'
import type { AppPage } from '../railNav'
import { useNavigation } from '../useNavigation'

const STORAGE_KEY = 'vokia.pagePings.v1'
const TASKS_PAGE: AppPage = 'backlog'
const ARTIFACTS_PAGE: AppPage = 'canvas'

interface StoredPings {
  pages: Record<number, AppPage[]>
  knownProjects: number[] | null
  newProject: boolean
}

function readStored(): StoredPings {
  const empty: StoredPings = { pages: {}, knownProjects: null, newProject: false }
  try {
    return { ...empty, ...(JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as Partial<StoredPings>) }
  } catch {
    return empty
  }
}

// Novidades que o usuário ainda não viu: mudou uma página que não estava aberta, ou surgiu um projeto.
export const usePagePings = defineStore('pagePings', () => {
  const navigation = useNavigation()
  const projects = useProjects()
  const state = ref(readStored())

  function save(): void {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state.value))
    } catch {
      // Sem armazenamento, as bolinhas valem só até fechar o app.
    }
  }

  const viewed = computed(() => ({ projectId: projects.selected?.id, page: navigation.page }))

  function has(projectId: number | undefined, page: AppPage): boolean {
    return projectId !== undefined && (state.value.pages[projectId]?.includes(page) ?? false)
  }

  function hasElsewhere(projectId: number | undefined): boolean {
    return state.value.newProject || Object.entries(state.value.pages).some(([id, pages]) => Number(id) !== projectId && pages.length > 0)
  }

  function mark(projectId: number, page: AppPage): void {
    if (has(projectId, page) || (viewed.value.projectId === projectId && viewed.value.page === page)) return
    state.value.pages[projectId] = [...(state.value.pages[projectId] ?? []), page]
    save()
  }

  function acknowledgeProjects(): void {
    if (!state.value.newProject) return
    state.value.newProject = false
    save()
  }

  watch(viewed, ({ projectId, page }) => {
    if (projectId === undefined || !has(projectId, page)) return
    state.value.pages[projectId] = state.value.pages[projectId].filter((entry) => entry !== page)
    save()
  })

  // Um projeto criado pelo próprio usuário já nasce selecionado, então não conta como novidade.
  watch(
    () => (projects.loaded ? projects.projects.map((project) => project.id) : null),
    (ids) => {
      if (ids === null) return
      const known = state.value.knownProjects
      if (known && ids.some((id) => !known.includes(id) && id !== projects.selected?.id)) state.value.newProject = true
      state.value.pages = Object.fromEntries(Object.entries(state.value.pages).filter(([id]) => ids.includes(Number(id))))
      state.value.knownProjects = ids
      save()
    },
    { immediate: true },
  )

  onEvent('backlog-changed', (event) => mark(event.projectId, TASKS_PAGE))
  onEvent('artifacts-changed', (event) => mark(event.projectId, ARTIFACTS_PAGE))

  return { has, hasElsewhere, acknowledgeProjects }
})
