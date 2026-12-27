import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useNavigation } from '../../../shell/useNavigation'
import { useProjects } from '../../projects/useProjects'
import { useEphemeral } from '../ephemeral/useEphemeral'
import { THREAD_STATUSES, type SidebarStatus } from './threadStatuses'

const STORAGE_KEY = 'vokia.sidebarScope.v1'

export type SidebarTab = 'threads' | 'channels'

interface StoredScope {
  allProjects: boolean
  tab: SidebarTab
  statuses: SidebarStatus[]
  open: Record<string, boolean>
}

const DEFAULTS: StoredScope = { allProjects: true, tab: 'threads', statuses: [], open: {} }

function readStored(): StoredScope {
  try {
    const parsed = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as Partial<StoredScope>
    return {
      allProjects: parsed.allProjects ?? DEFAULTS.allProjects,
      tab: parsed.tab === 'channels' ? 'channels' : 'threads',
      statuses: THREAD_STATUSES.filter((status) => parsed.statuses?.includes(status)),
      open: { ...parsed.open },
    }
  } catch {
    return { ...DEFAULTS }
  }
}

// O que a sidebar mostra. "All projects" é só um modo dela: o banco continua com um projeto selecionado.
export const useSidebarScope = defineStore('sidebarScope', () => {
  const projects = useProjects()
  const navigation = useNavigation()
  const ephemeral = useEphemeral()
  const stored = readStored()
  const allRequested = ref(stored.allProjects)
  const tab = ref<SidebarTab>(stored.tab)
  const statuses = ref<SidebarStatus[]>(stored.statuses)
  const openSections = ref<Record<string, boolean>>(stored.open)
  const expandedSections = ref<Record<string, boolean>>({})

  const allProjects = computed(() => allRequested.value || projects.selected === null)
  const project = computed(() => (allProjects.value ? null : projects.selected))
  const showsChannels = computed(() => project.value !== null && tab.value === 'channels')

  watch(
    [allRequested, tab, statuses, openSections],
    () => {
      const next: StoredScope = { allProjects: allRequested.value, tab: tab.value, statuses: statuses.value, open: openSections.value }
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
      } catch {
        // Sem armazenamento, as escolhas valem só nesta sessão.
      }
    },
    { deep: true },
  )

  // Com um projeto só ele é a escolha, e continua escolhido quando o segundo chega.
  watch(
    () => projects.projects.length,
    (count) => {
      if (count === 1) allRequested.value = false
    },
    { immediate: true },
  )

  function showAllProjects(): void {
    allRequested.value = projects.projects.length !== 1
    ephemeral.resetDraft()
    navigation.openHome()
  }

  // Trocar de projeto com uma página aberta mantém a página; fora disso, abre a tela de nova thread dele.
  async function showProject(projectId: number): Promise<void> {
    if (projects.selected?.id !== projectId) await projects.select(projectId)
    allRequested.value = false
    if (navigation.page === 'work-hub' || navigation.page === 'novo-projeto') {
      ephemeral.resetDraft()
      navigation.openHome()
    }
  }

  function toggleStatus(status: SidebarStatus): void {
    statuses.value = statuses.value.includes(status) ? statuses.value.filter((entry) => entry !== status) : [...statuses.value, status]
  }

  function clearStatuses(): void {
    statuses.value = []
  }

  function setOpen(section: string, open: boolean): void {
    openSections.value = { ...openSections.value, [section]: open }
  }

  function toggleExpanded(section: string): void {
    expandedSections.value = { ...expandedSections.value, [section]: !expandedSections.value[section] }
  }

  return {
    allProjects,
    project,
    tab,
    showsChannels,
    statuses,
    openSections,
    expandedSections,
    showAllProjects,
    showProject,
    toggleStatus,
    clearStatuses,
    setOpen,
    toggleExpanded,
  }
})
