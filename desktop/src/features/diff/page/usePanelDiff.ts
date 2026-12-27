import { defineStore } from 'pinia'
import { computed, markRaw, watch } from 'vue'
import { useSidePanel } from '../../sidePanel/useSidePanel'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import { useDiffPage } from './useDiffPage'

// Estado compartilhado entre a aba Diff & review do painel lateral e a aba de alterados na coluna Files.
export const usePanelDiff = defineStore('panelDiff', () => {
  const panel = useSidePanel()
  const tree = useWorkspaceTree()

  const active = computed(() => (panel.tabsShown && panel.activeKind === 'diff') || (panel.filesShown && tree.onlyChanged))

  const page = markRaw(
    useDiffPage({
      embeddedTarget: () => panel.diffTarget,
      autoMount: false,
      shouldLoad: () => active.value,
      onMutated: () => tree.refreshAll(),
    }),
  )

  const gitSignature = computed(() => tree.gitEntries.map((entry) => `${entry.path}:${entry.status}`).join('\n'))

  watch(
    active,
    (isActive) => {
      if (!isActive) return
      page.applyOpeningTarget()
      void page.refreshAll()
    },
    { immediate: true },
  )

  watch(
    () => (tree.usingWorktree ? tree.activeRoot : null),
    (nextRoot) => {
      if (page.scope.rootPath.value === nextRoot) return
      page.scope.rootPath.value = nextRoot
      if (active.value) void page.refreshAll()
    },
    { immediate: true },
  )

  watch(
    () => tree.gitRevision,
    () => {
      if (active.value) void page.changes.load({ silent: true, showSelection: page.tab.value === 'changes' })
    },
  )

  watch(gitSignature, () => {
    if (active.value) void page.git.loadSummary()
  })

  return { page, active }
})
