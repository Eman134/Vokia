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
  const tabsShown = computed(() => !suspended.value && tabsOpen.value)
  const columnShown = computed(() => !suspended.value && (choosing.value || tabsOpen.value))
  const filesShown = computed(() => !suspended.value && tree.visible)
  const shown = computed(() => columnShown.value || filesShown.value)
  const activeKind = computed(() => (tree.activeFilePath ? panelTabKind(tree.activeFilePath) : null))

  function hide(): void {
    if (!shown.value) return
    filesHidden = filesShown.value
    choosing.value = false
    if (tabsShown.value) tree.setEditorLayout('collapsed')
    tree.setOpen(false)
  }

  // Volta ao que estava à vista; sem nada para voltar, pergunta o que mostrar.
  function show(): void {
    const restoresFiles = filesHidden && tree.available
    filesHidden = false
    if (restoresFiles) tree.setOpen(true)
    if (tree.openFiles.length > 0) tree.setEditorLayout('split')
    else if (!restoresFiles) choosing.value = true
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
    tree.setOpen(true)
  }

  async function openTab(key: string): Promise<void> {
    choosing.value = false
    await tree.selectOpenFile(key)
    tree.keepFileOpen(key)
  }

  async function openDiff(target: DiffTarget | null = null): Promise<void> {
    diffTarget.value = target
    await openTab(DIFF_TAB_KEY)
  }

  async function openTerminal(): Promise<void> {
    await pty.moveToPanel()
    await openTab(TERMINAL_TAB_KEY)
    if (pty.totalCount === 0) pty.openPalette(null, { inPanel: true })
  }

  async function openArtifact(artifactId: string): Promise<void> {
    choosing.value = false
    await tree.openArtifact(artifactId)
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
      if (path) choosing.value = false
    },
  )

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
    choose,
    openFiles,
    openTab,
    openDiff,
    openTerminal,
    openArtifact,
    toggleExpanded,
  }
})
