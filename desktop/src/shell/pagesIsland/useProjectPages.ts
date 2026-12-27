import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useBacklog } from '../../features/backlog/useBacklog'
import { usePrototypeEditor } from '../../features/prototype/usePrototypeEditor'
import { useProjects } from '../../features/projects/useProjects'
import { usePtyTerminals } from '../../features/terminal/usePtyTerminals'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useWorkHub } from '../../features/workHub/useWorkHub'
import { useProjectGit } from '../../features/workspaceTree/useProjectGit'
import { useSidePanel } from '../../features/sidePanel/useSidePanel'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import { VISIBLE_PROJECT_TOOLS, type AppPage } from '../railNav'
import { useSidebarVisibility } from '../sidebar/useSidebarVisibility'
import { useNavigation } from '../useNavigation'
import { useShellLayout } from '../useShellLayout'
import { usePagePings } from './usePagePings'

// Files não é página: abre a coluna de arquivos ao lado da página atual.
export const FILES_TARGET = 'files'
export type ProjectPageTarget = AppPage | typeof FILES_TARGET

const PAGES_WITHOUT_ISLAND: ReadonlySet<AppPage> = new Set(['novo-projeto', 'onboarding'])
const GLOBAL_PAGES: ReadonlySet<AppPage> = new Set(['inbox', 'estatisticas', 'skills'])
const DONE_COLUMN = 'Done'

// Páginas do projeto mostradas na ilha ou na SubActionsBar, e o projeto a que elas se referem.
export const useProjectPages = defineStore('projectPages', () => {
  // Criado junto para ouvir as mudanças desde o início, com os ícones na tela ou não.
  usePagePings()
  const navigation = useNavigation()
  const layout = useShellLayout()
  const sidebar = useSidebarVisibility()
  const projects = useProjects()
  const scope = useSidebarScope()
  const workHub = useWorkHub()
  const backlog = useBacklog()
  const terminals = usePtyTerminals()
  const workspaceTree = useWorkspaceTree()
  const sidePanel = useSidePanel()
  const prototypeEditor = usePrototypeEditor()
  const isDiffOpen = computed(() => sidePanel.isDiffActive)
  // Página pedida sem projeto definido: abre assim que o usuário escolher um.
  const pendingPage = ref<ProjectPageTarget | null>(null)
  // Terminais e editor em tela cheia cobrem a página atual sem trocá-la.
  const pageCovered = computed(() => terminals.workspaceOpen || workspaceTree.isEditorPageActive)
  // Projeto escolhido na ilha enquanto a tela é global ou sem projeto, sem sair da aba atual nem de All projects.
  const pickedProjectId = ref<number | null>(null)

  watch(
    [() => scope.allProjects, () => navigation.page, () => navigation.workView.kind, () => workHub.selectedRoom?.id],
    ([allProjects, page, viewKind, roomId], [prevAllProjects, _prevPage, _prevViewKind, prevRoomId]) => {
      if ((allProjects && !prevAllProjects) || roomId !== prevRoomId || (!GLOBAL_PAGES.has(page) && page !== 'work-hub') || viewKind === 'conversation') {
        pickedProjectId.value = null
      }
    },
  )

  const project = computed(() => {
    if (pickedProjectId.value !== null) {
      const picked = projects.projects.find((candidate) => candidate.id === pickedProjectId.value)
      if (picked) return picked
    }
    if (navigation.page === 'work-hub' && navigation.workView.kind === 'room') {
      const roomProject = projects.projects.find((candidate) => candidate.id === workHub.selectedRoom?.projectId)
      return roomProject ?? scope.project
    }
    if (navigation.page === 'work-hub' && navigation.workView.kind === 'home' && workHub.draftRoom.projectId !== null) {
      const draftProject = projects.projects.find((candidate) => candidate.id === workHub.draftRoom.projectId)
      if (draftProject) return draftProject
    }
    const isGlobal = GLOBAL_PAGES.has(navigation.page) || (navigation.page === 'work-hub' && navigation.workView.kind === 'home')
    if (scope.allProjects && isGlobal) {
      // Sem thread com projeto, o protótipo aberto no panel define o projeto do trilho.
      const prototypeProject =
        navigation.page === 'work-hub' && prototypeEditor.active && prototypeEditor.projectId !== null
          ? projects.projects.find((candidate) => candidate.id === prototypeEditor.projectId)
          : undefined
      return prototypeProject ?? null
    }
    return projects.selected
  })
  const git = useProjectGit(project)

  watch(git.branch, (_branch, previous) => {
    if (previous !== null && project.value?.id === projects.selected?.id) void workspaceTree.refreshAll()
  })

  const pages = computed(() => VISIBLE_PROJECT_TOOLS.filter((item) => !layout.hiddenPages.includes(item.page)))
  const available = computed(() => projects.projects.length > 0 && !PAGES_WITHOUT_ISLAND.has(navigation.page))
  // Com a árvore de arquivos aberta, as páginas vão para o rodapé dela: uma coluna só para ícones sobraria vazia.
  const inIslandMode = computed(() => available.value && (layout.pagesPlacement === 'island' || layout.pagesPlacement === 'fixed'))
  const alwaysComplete = computed(() => layout.pagesPlacement === 'fixed')
  // Em janela estreita não cabe uma coluna sempre aberta: a ilha assume.
  const columnFixed = computed(() => inIslandMode.value && alwaysComplete.value && !sidebar.narrow && !workspaceTree.visible)
  const floating = computed(() => inIslandMode.value && !columnFixed.value && !workspaceTree.visible)
  const docked = computed(() => inIslandMode.value && workspaceTree.visible)
  const isFilesOpen = computed(() => sidePanel.isFilesActive)
  const filesAvailable = computed(() => project.value === null || project.value.path.trim() !== '')
  const openTasks = computed(() =>
    project.value !== null && project.value.id === projects.selected?.id ? backlog.items.filter((item) => item.column !== DONE_COLUMN).length : 0,
  )

  // A contagem vem do escopo que o Diff abre, sempre o do projeto selecionado.
  const changedFiles = computed(() => (project.value !== null && project.value.id === projects.selected?.id ? workspaceTree.changedCount : 0))

  const isShowing = (page: AppPage): boolean => !pageCovered.value && navigation.page === page
  const isOpen = (page: AppPage): boolean => (page === 'diff' ? isDiffOpen.value : isShowing(page))

  async function open(page: ProjectPageTarget): Promise<void> {
    if (page === FILES_TARGET) {
      if (isFilesOpen.value || isDiffOpen.value) return sidePanel.toggleFiles()
      if (project.value === null) {
        pendingPage.value = page
        return
      }
      if (projects.selected?.id !== project.value.id) await projects.select(project.value.id)
      sidePanel.openFiles()
      return
    }
    if (page === 'diff') {
      if (isDiffOpen.value) return sidePanel.closeDiff()
      if (project.value === null) {
        pendingPage.value = page
        return
      }
      if (projects.selected?.id !== project.value.id) await projects.select(project.value.id)
      await sidePanel.openDiff()
      return
    }
    if (isShowing(page)) {
      if (scope.allProjects && navigation.workView.kind === 'home' && project.value !== null) {
        pickedProjectId.value = project.value.id
      }
      navigation.goTo('work-hub')
      return
    }
    if (project.value === null) {
      pendingPage.value = page
      return
    }
    if (projects.selected?.id !== project.value.id) await projects.select(project.value.id)
    navigation.goTo(page)
  }

  async function pickProject(projectId: number): Promise<void> {
    const target = pendingPage.value
    pendingPage.value = null
    pickedProjectId.value = projectId
    if (projects.selected?.id !== projectId) await projects.select(projectId)
    if (target === FILES_TARGET) sidePanel.openFiles()
    else if (target === 'diff') await sidePanel.openDiff()
    else if (target !== null) navigation.goTo(target)
  }

  return { project, git, pages, available, floating, docked, columnFixed, alwaysComplete, isFilesOpen, filesAvailable, openTasks, changedFiles, isOpen, isDiffOpen, pendingPage, open, pickProject }
})
