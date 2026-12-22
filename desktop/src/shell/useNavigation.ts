import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import type { Project } from '../features/projects/projectsApi'
import { useProjects } from '../features/projects/useProjects'
import { useUserProfile } from '../features/profile/useUserProfile'
import { useTriage } from '../features/backlog/useTriage'
import { useFeed } from '../features/team/useFeed'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import { useWorkspaceTree } from '../features/workspaceTree/useWorkspaceTree'
import { DEFAULT_PAGE, PROJECT_LIST_PAGE, isProjectPage, type AppPage } from './railNav'
import { PROJECTS_SECTION_TITLE } from '../features/settings/configuracoesSample'

export interface PendingMessageTarget {
  time: number
  from: string
  text: string
  channelId?: number | null
  itemId?: string | null
}

const ARTIFACTS_PAGE: AppPage = 'canvas'

export const useNavigation = defineStore('navigation', () => {
  const profile = useUserProfile()
  // Perfil incompleto abre o onboarding antes do resto do app; main.ts carrega o perfil antes de montar.
  const page = ref<AppPage>(profile.pendingStep === null ? DEFAULT_PAGE : 'onboarding')
  // Salva a página atual ao entrar no modo expandido do editor para restaurá-la ao recolher.
  const savedPageBeforeEditor = ref<AppPage | null>(null)
  const pendingArtifactPlanId = ref<string | null>(null)
  const pendingArtifactDocumentId = ref<string | null>(null)
  const pendingArtifactGroupId = ref<string | null>(null)
  // Página de onde um artefato foi aberto (ex.: a conversa), para o Back da página Work voltar a ela.
  const artifactReturnPage = ref<AppPage | null>(null)
  const pendingSettingsSection = ref<string | null>(null)
  const pendingCardId = ref<string | null>(null)
  const pendingMessageTarget = ref<PendingMessageTarget | null>(null)
  const pendingDiffTarget = ref<{ rootPath?: string | null; baseRef?: string | null; targetRef?: string | null } | null>(null)
  const projects = useProjects()
  // Só na sessão: a lembrança não é persistida no banco.
  const lastPageByProject = new Map<number, AppPage>()
  const hasNoProject = computed(() => projects.loaded && projects.selected === null)

  // Cobre o início sem projeto e a exclusão do último, quando a página atual já é de projeto.
  watch(hasNoProject, (noProject) => {
    if (noProject && isProjectPage(page.value)) page.value = PROJECT_LIST_PAGE
  })

  function rememberedPage(projectId: number): AppPage {
    return lastPageByProject.get(projectId) ?? DEFAULT_PAGE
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
    const pty = usePtyTerminals()
    if (pty.workspaceOpen && !pty.docked) {
      pty.closeWorkspace()
    }
    const workspaceTree = useWorkspaceTree()
    if (workspaceTree.isEditorPageActive) {
      // Clicar em outra página recolhe e minimiza o editor, mantendo apenas Files fixado.
      savedPageBeforeEditor.value = null
      workspaceTree.setEditorLayout('collapsed')
    }
    if (target !== ARTIFACTS_PAGE) artifactReturnPage.value = null
    const selected = projects.selected
    if (selected && isProjectPage(target)) {
      lastPageByProject.set(selected.id, target)
    }
    page.value = selected === null && isProjectPage(target) ? PROJECT_LIST_PAGE : target
  }

  async function enterProject(project: Project): Promise<void> {
    await projects.select(project.id)
    // Outra seleção começou depois desta: quem manda na aba é a última.
    if (projects.selected?.id !== project.id) return
    goTo(rememberedPage(project.id))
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

  function openPlanArtifact(itemId: string): void {
    pendingArtifactPlanId.value = itemId
    goToArtifacts()
  }

  function takePendingPlanId(): string | null {
    const id = pendingArtifactPlanId.value
    pendingArtifactPlanId.value = null
    return id
  }

  function openArtifactDocument(artifactId: string): void {
    pendingArtifactDocumentId.value = artifactId
    goToArtifacts()
  }

  function takePendingArtifactDocumentId(): string | null {
    const id = pendingArtifactDocumentId.value
    pendingArtifactDocumentId.value = null
    return id
  }

  function openArtifactGroup(groupId: string): void {
    pendingArtifactGroupId.value = groupId
    goToArtifacts()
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

  function openMessage(target: PendingMessageTarget): void {
    pendingMessageTarget.value = target
    goTo('conversas')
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
    goTo('conversas')
  }

  function openDiff(target?: { rootPath?: string | null; baseRef?: string | null; targetRef?: string | null }): void {
    pendingDiffTarget.value = target ?? null
    goTo('diff')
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
    pendingSettingsSection,
    pendingCardId,
    pendingMessageTarget,
    pendingDiffTarget,
    goTo,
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
    takePendingSettingsSection,
    openCard,
    takePendingCardId,
    openMessage,
    takePendingMessageTarget,
    openTriage,
    rememberedPage,
    enterProject,
  }
})
