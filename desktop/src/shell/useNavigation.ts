import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import type { Project } from '../features/projects/projectsApi'
import { useProjects } from '../features/projects/useProjects'
import { useUserProfile } from '../features/profile/useUserProfile'
import { useTriage } from '../features/backlog/useTriage'
import { useEphemeral } from '../features/workHub/ephemeral/useEphemeral'
import { useFeed } from '../features/team/useFeed'
import { useSidePanel, type DiffTarget } from '../features/sidePanel/useSidePanel'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import { useWorkspaceTree } from '../features/workspaceTree/useWorkspaceTree'
import { PROJECT_LIST_PAGE, WORK_PAGE, isProjectPage, type AppPage } from './railNav'
import { PROJECTS_SECTION_TITLE } from '../features/settings/configuracoesSample'

export interface PendingMessageTarget {
  time: number
  from: string
  text: string
  channelId?: number | null
  itemId?: string | null
}

// O que a página Work mostra: a tela inicial, a conversa do projeto aberto (feed.screen) ou uma conversa sem card.
export type WorkView = { kind: 'home' } | { kind: 'conversation' } | { kind: 'room'; roomId: string }

const ARTIFACTS_PAGE: AppPage = 'canvas'
const HOME_VIEW: WorkView = { kind: 'home' }

export const useNavigation = defineStore('navigation', () => {
  const profile = useUserProfile()
  // Perfil incompleto abre o onboarding antes do resto do app; main.ts carrega o perfil antes de montar.
  const page = ref<AppPage>(profile.pendingStep === null ? WORK_PAGE : 'onboarding')
  // Salva a página atual ao entrar no modo expandido do editor para restaurá-la ao recolher.
  const savedPageBeforeEditor = ref<AppPage | null>(null)
  const pendingArtifactPlanId = ref<string | null>(null)
  const pendingArtifactDocumentId = ref<string | null>(null)
  const pendingArtifactGroupId = ref<string | null>(null)
  // Página de onde um artefato foi aberto (ex.: a conversa), para o Back da página Work voltar a ela.
  const artifactReturnPage = ref<AppPage | null>(null)
  // Configurações abre em modal sobre a página atual: `page` não muda.
  const settingsOpen = ref(false)
  const pendingSettingsSection = ref<string | null>(null)
  const pendingCardId = ref<string | null>(null)
  const pendingAgentId = ref<string | null>(null)
  const pendingRoleName = ref<string | null>(null)
  const pendingMessageTarget = ref<PendingMessageTarget | null>(null)
  const pendingDiffTarget = ref<{ rootPath?: string | null; baseRef?: string | null; targetRef?: string | null } | null>(null)
  const projects = useProjects()
  const workView = ref<WorkView>(HOME_VIEW)
  const conversationOpen = computed(() => page.value === WORK_PAGE && workView.value.kind === 'conversation')
  // Só na sessão: a lembrança não é persistida no banco.
  const lastPageByProject = new Map<number, AppPage>()
  const hasNoProject = computed(() => projects.loaded && projects.selected === null)

  // Cobre o início sem projeto e a exclusão do último, quando a página atual já é de projeto.
  watch(hasNoProject, (noProject) => {
    if (!noProject) return
    if (workView.value.kind === 'conversation') workView.value = HOME_VIEW
    if (isProjectPage(page.value)) page.value = PROJECT_LIST_PAGE
  })

  function rememberedPage(projectId: number): AppPage {
    return lastPageByProject.get(projectId) ?? WORK_PAGE
  }

  function enterEditorPage(): void {
    if (savedPageBeforeEditor.value === null) {
      savedPageBeforeEditor.value = page.value
    }
  }

  function restoreSavedPageFromEditor(): void {
    if (savedPageBeforeEditor.value !== null) {
      const target = savedPageBeforeEditor.value
      savedPageBeforeEditor.value = null
      page.value = target
    }
  }

  function goTo(target: AppPage): void {
    if (target === 'projetos') {
      openSettingsSection(PROJECTS_SECTION_TITLE)
      return
    }
    if (target === 'config') {
      settingsOpen.value = true
      return
    }
    if (target === 'diff') {
      openDiff()
      return
    }
    closeSettings()
    const pty = usePtyTerminals()
    if (pty.workspaceOpen) {
      pty.closeWorkspace()
    }
    const workspaceTree = useWorkspaceTree()
    if (workspaceTree.isEditorPageActive) {
      // Clicar em outra página devolve o panel para o lado dela.
      savedPageBeforeEditor.value = null
      workspaceTree.setEditorLayout('split')
    }
    if (target !== ARTIFACTS_PAGE) artifactReturnPage.value = null
    const selected = projects.selected
    if (selected && (isProjectPage(target) || target === WORK_PAGE)) {
      lastPageByProject.set(selected.id, target)
    }
    page.value = selected === null && isProjectPage(target) ? PROJECT_LIST_PAGE : target
  }

  function openWork(view: WorkView): void {
    workView.value = view
    goTo(WORK_PAGE)
  }

  function openHome(): void {
    openWork(HOME_VIEW)
  }

  function openConversation(): void {
    openWork(projects.selected === null ? HOME_VIEW : { kind: 'conversation' })
  }

  function openRoom(roomId: string): void {
    openWork({ kind: 'room', roomId })
  }

  async function enterProject(project: Project): Promise<void> {
    await projects.select(project.id)
    // Outra seleção começou depois desta: quem manda na aba é a última.
    if (projects.selected?.id !== project.id) return
    const remembered = rememberedPage(project.id)
    if (remembered === WORK_PAGE) {
      useEphemeral().resetDraft()
      openHome()
    } else goTo(remembered)
  }

  function goToArtifacts(): void {
    if (page.value !== ARTIFACTS_PAGE) artifactReturnPage.value = page.value
    goTo(ARTIFACTS_PAGE)
  }

  function takeArtifactReturnPage(): AppPage | null {
    const origin = artifactReturnPage.value
    artifactReturnPage.value = null
    return origin
  }

  function withArtifactProject(projectId: number | null | undefined, open: () => void): void {
    if (projectId != null && projects.selected?.id !== projectId) {
      void projects.select(projectId).then(() => {
        if (projects.selected?.id === projectId) open()
      })
      return
    }
    open()
  }

  function openPlanArtifact(itemId: string, projectId?: number | null): void {
    withArtifactProject(projectId, () => {
      pendingArtifactPlanId.value = itemId
      goToArtifacts()
    })
  }

  function takePendingPlanId(): string | null {
    const id = pendingArtifactPlanId.value
    pendingArtifactPlanId.value = null
    return id
  }

  function openArtifactDocument(artifactId: string, projectId?: number | null): void {
    withArtifactProject(projectId, () => {
      pendingArtifactDocumentId.value = artifactId
      goToArtifacts()
    })
  }

  function takePendingArtifactDocumentId(): string | null {
    const id = pendingArtifactDocumentId.value
    pendingArtifactDocumentId.value = null
    return id
  }

  function openArtifactGroup(groupId: string, projectId?: number | null): void {
    withArtifactProject(projectId, () => {
      pendingArtifactGroupId.value = groupId
      goToArtifacts()
    })
  }

  function takePendingArtifactGroupId(): string | null {
    const id = pendingArtifactGroupId.value
    pendingArtifactGroupId.value = null
    return id
  }

  function openSettingsSection(sectionTitle: string): void {
    pendingSettingsSection.value = sectionTitle
    goTo('config')
  }

  function closeSettings(): void {
    settingsOpen.value = false
  }

  function takePendingSettingsSection(): string | null {
    const section = pendingSettingsSection.value
    pendingSettingsSection.value = null
    return section
  }

  function openCard(itemId: string): void {
    pendingCardId.value = itemId
    goTo('backlog')
  }

  function takePendingCardId(): string | null {
    const id = pendingCardId.value
    pendingCardId.value = null
    return id
  }

  function openAgent(agentId: string): void {
    pendingAgentId.value = agentId
    goTo('agentes')
  }

  function takePendingAgentId(): string | null {
    const id = pendingAgentId.value
    pendingAgentId.value = null
    return id
  }

  function openRole(roleName: string): void {
    pendingRoleName.value = roleName
    goTo('agentes')
  }

  function takePendingRoleName(): string | null {
    const name = pendingRoleName.value
    pendingRoleName.value = null
    return name
  }

  function openMessage(target: PendingMessageTarget): void {
    pendingMessageTarget.value = target
    openConversation()
  }

  function takePendingMessageTarget(): PendingMessageTarget | null {
    const target = pendingMessageTarget.value
    pendingMessageTarget.value = null
    return target
  }

  function openTriage(itemId?: string): void {
    if (itemId !== undefined) {
      useTriage().selectedTriageId = itemId
      useFeed().showScreen({ kind: 'thread', itemId })
    } else {
      useFeed().showScreen({ kind: 'channel', channel: 'geral' })
    }
    openConversation()
  }

  function openDiff(target?: DiffTarget): void {
    void useSidePanel().openDiff(target ?? null)
  }

  function takePendingDiffTarget() {
    const next = pendingDiffTarget.value
    pendingDiffTarget.value = null
    return next
  }

  return {
    page,
    savedPageBeforeEditor,
    enterEditorPage,
    restoreSavedPageFromEditor,
    pendingArtifactPlanId,
    pendingArtifactDocumentId,
    pendingArtifactGroupId,
    settingsOpen,
    pendingSettingsSection,
    pendingCardId,
    pendingAgentId,
    pendingRoleName,
    pendingMessageTarget,
    pendingDiffTarget,
    workView,
    conversationOpen,
    goTo,
    openHome,
    openConversation,
    openRoom,
    openDiff,
    takePendingDiffTarget,
    openPlanArtifact,
    takePendingPlanId,
    openArtifactDocument,
    takePendingArtifactDocumentId,
    openArtifactGroup,
    takePendingArtifactGroupId,
    takeArtifactReturnPage,
    openSettingsSection,
    closeSettings,
    takePendingSettingsSection,
    openCard,
    takePendingCardId,
    openAgent,
    takePendingAgentId,
    openRole,
    takePendingRoleName,
    openMessage,
    takePendingMessageTarget,
    openTriage,
    rememberedPage,
    enterProject,
  }
})
