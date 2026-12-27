import { defineStore } from 'pinia'
import { computed, ref, shallowRef, watch } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { useShellLayout } from '../../shell/useShellLayout'
import { useProjects } from '../projects/useProjects'
import { usePtyTerminals } from '../terminal/usePtyTerminals'
import { readStored, writeStored } from '../workspaceTree/store/storedPreference'
import { DIFF_TAB_KEY, TERMINAL_TAB_KEY, panelTabKind } from '../workspaceTree/store/panelTabs'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { panelStorageKey, parsePanel, serializePanel } from './panelPersistence'

export interface DiffTarget {
  rootPath?: string | null
  baseRef?: string | null
  targetRef?: string | null
}

// A área à direita: a coluna de abas (conteúdo) e a coluna Files. As abas em si vivem na store do workspace.
export const useSidePanel = defineStore('sidePanel', () => {
  const tree = useWorkspaceTree()
  const pty = usePtyTerminals()
  const projects = useProjects()
  const shellLayout = useShellLayout()
  const navigation = useNavigation()
  const choosing = ref(false)
  const diffTarget = shallowRef<DiffTarget | null>(null)
  // Onde o terminal é desenhado quando a aba dele está à vista.
  const terminalHost = shallowRef<HTMLElement | null>(null)
  let filesHidden = false
  let hiddenByFocusMode = false

  // O onboarding ocupa a janela inteira: o panel só some da vista, e o que estava aberto volta ao sair dele.
  const suspended = computed(() => navigation.page === 'onboarding')
  const tabsOpen = computed(() => tree.openFiles.length > 0 && (tree.editorLayout === 'split' || tree.editorLayout === 'full'))
  const activeKind = computed(() => (tree.activeFilePath ? panelTabKind(tree.activeFilePath) : null))
  // Na página de Terminais a aba Terminal não tem o que mostrar: a instância única está na página.
  const terminalTabAway = computed(() => pty.workspaceOpen && activeKind.value === 'terminal')
  const tabsShown = computed(() => !suspended.value && tabsOpen.value && !terminalTabAway.value)
  const columnShown = computed(() => !suspended.value && (choosing.value || tabsShown.value))
  const filesShown = computed(() => !suspended.value && tree.visible)
  const shown = computed(() => columnShown.value || filesShown.value)

  function hide(): void {
    if (!shown.value) return
    filesHidden = filesShown.value
    choosing.value = false
    if (tabsShown.value) tree.setEditorLayout('collapsed')
    tree.setOpen(false)
  }

  // No Diff, o botão da barra de abas devolve a coluna ao modo Files em vez de levá-la junto.
  function hideColumn(): void {
    if (!isDiffActive.value) return hide()
    choosing.value = false
    tree.setEditorLayout('collapsed')
  }

  // Volta ao que estava à vista; sem nada para voltar, pergunta o que mostrar.
  function show(): void {
    const restoresFiles = filesHidden && tree.available
    filesHidden = false
    if (restoresFiles) tree.setOpen(true)
    if (tree.openFiles.length > 0) tree.setEditorLayout('split')
    if (!restoresFiles && (tree.openFiles.length === 0 || terminalTabAway.value)) choosing.value = true
  }

  // O botão é do panel: com só a coluna Files à vista, ele abre o panel ao lado em vez de fechá-la.
  function toggle(): void {
    if (columnShown.value) hide()
    else if (filesShown.value) choose()
    else show()
  }

  function choose(): void {
    choosing.value = true
    if (tree.openFiles.length > 0) tree.setEditorLayout('split')
  }

  function openFiles(): void {
    choosing.value = false
    if (!isDiffActive.value) tree.onlyChanged = false
    tree.setOpen(true)
  }

  async function openTab(key: string): Promise<void> {
    choosing.value = false
    await tree.selectOpenFile(key)
    tree.keepFileOpen(key)
  }

  // A aba Terminal traz os terminais da página para o panel; as demais só mudam o que está à vista.
  async function selectTab(key: string): Promise<void> {
    if (pty.workspaceOpen && panelTabKind(key) === 'terminal') return openTerminal()
    choosing.value = false
    await tree.selectOpenFile(key)
  }

  async function openDiff(target: DiffTarget | null = null): Promise<void> {
    diffTarget.value = target
    choosing.value = false
    // Abre como prévia: fecha ao sair do modo, a não ser que o usuário a mantenha.
    await tree.selectOpenFile(DIFF_TAB_KEY)
    if (tree.available) {
      tree.setOpen(true)
      if (tree.hasGit) tree.onlyChanged = true
    }
  }

  async function closeDiffPreview(): Promise<void> {
    if (tree.previewFilePath === DIFF_TAB_KEY) await tree.closeOpenFile(DIFF_TAB_KEY)
  }

  // Tira o Diff da vista sem fechar a aba mantida.
  async function leaveDiffTab(): Promise<void> {
    await closeDiffPreview()
    if (!isDiffActive.value) return
    const other = tree.openFiles.find((key) => key !== DIFF_TAB_KEY)
    if (other) await tree.selectOpenFile(other)
    else tree.setEditorLayout('collapsed')
  }

  // Sai do modo Diff fechando o panel: as abas mantidas ficam guardadas para quando ele voltar.
  async function closeDiff(): Promise<void> {
    await closeDiffPreview()
    if (tabsOpen.value) tree.setEditorLayout('collapsed')
    tree.setOpen(false)
  }

  // Files e Diff são modos exclusivos da mesma coluna: vindo do Diff, o panel segue aberto.
  async function toggleFiles(): Promise<void> {
    if (isDiffActive.value) {
      await leaveDiffTab()
      openFiles()
    } else if (tree.visible) tree.setOpen(false)
    else openFiles()
  }

  async function openTerminal(): Promise<void> {
    await pty.moveToPanel()
    await openTab(TERMINAL_TAB_KEY)
    if (pty.totalCount === 0) pty.openPalette(null, { inPanel: true })
  }

  async function openArtifact(artifactId: string, projectId?: number | null): Promise<void> {
    choosing.value = false
    await tree.openArtifact(artifactId, projectId)
  }

  function toggleExpanded(): void {
    if (activeKind.value === 'terminal') return void pty.openFullScreen()
    tree.setEditorLayout(tree.editorLayout === 'full' ? 'split' : 'full')
  }

  // Terminal no panel é uma aba como as outras; fechá-la devolve os terminais à tela cheia, sem encerrar nada.
  watch(
    () => pty.dockMode,
    (inPanel) => {
      if (inPanel) tree.addTab(TERMINAL_TAB_KEY)
      else if (tree.openFiles.includes(TERMINAL_TAB_KEY)) void tree.discardFile(TERMINAL_TAB_KEY)
    },
    { immediate: true },
  )
  watch(
    () => tree.openFiles.includes(TERMINAL_TAB_KEY),
    (hasTab) => {
      if (!hasTab && pty.dockMode) pty.leavePanel()
    },
  )

  watch(
    () => tree.activeFilePath,
    (path) => {
      if (path && !terminalTabAway.value) choosing.value = false
    },
  )

  // A aba Diff e o modo "só alterados" da coluna andam juntos: sair de um sai do outro.
  const isDiffActive = computed(() => tabsShown.value && activeKind.value === 'diff')
  const isFilesActive = computed(() => filesShown.value && !isDiffActive.value)
  watch(
    [isDiffActive, () => tree.hasGit],
    ([isDiff, hasGit], [wasDiff]) => {
      if (isDiff && tree.available) tree.setOpen(true)
      if (isDiff || wasDiff) tree.onlyChanged = isDiff && hasGit
    },
  )
  // O Diff não existe sem a coluna: fechá-la encerra o modo.
  watch(
    () => tree.open,
    (isOpen) => {
      if (!isOpen && isDiffActive.value) void closeDiff()
    },
  )

  // O botão de alterados da coluna entra no Diff, já com o panel aberto, e sai dele.
  async function toggleOnlyChanged(): Promise<void> {
    if (!tree.onlyChanged) return openDiff()
    tree.onlyChanged = false
    if (isDiffActive.value) await leaveDiffTab()
  }

  let owner: number | null = null
  function snapshot(): string {
    return serializePanel({
      tabs: tree.openFiles,
      pinned: [...tree.pinnedFiles],
      active: tree.activeFilePath,
      roots: tree.tabRoots,
      shown: tabsOpen.value,
    })
  }
  watch(
    () => projects.selected?.id ?? null,
    (projectId) => {
      owner = projectId
      if (projectId === null) return
      const saved = parsePanel(readStored(panelStorageKey(projectId)))
      tree.restoreTabs(saved, saved.shown)
      if (pty.dockMode) tree.addTab(TERMINAL_TAB_KEY)
    },
    { immediate: true },
  )
  watch(snapshot, (serialized) => {
    if (owner !== null) writeStored(panelStorageKey(owner), serialized)
  })

  watch(
    () => shellLayout.isFocusMode,
    (focused) => {
      if (focused && shown.value) {
        hiddenByFocusMode = true
        hide()
      } else if (!focused && hiddenByFocusMode) {
        hiddenByFocusMode = false
        show()
      }
    },
  )

  return {
    choosing,
    diffTarget,
    terminalHost,
    tabsShown,
    columnShown,
    filesShown,
    shown,
    activeKind,
    toggle,
    show,
    hide,
    hideColumn,
    choose,
    openFiles,
    openTab,
    selectTab,
    openDiff,
    closeDiff,
    toggleFiles,
    isDiffActive,
    isFilesActive,
    toggleOnlyChanged,
    openTerminal,
    openArtifact,
    toggleExpanded,
  }
})
