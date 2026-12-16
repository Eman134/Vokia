import { computed } from 'vue'
import { useWorkspaceTree } from '../useWorkspaceTree'

export function useScopeLabel() {
  const tree = useWorkspaceTree()
  const worktree = computed(() => (tree.usingWorktree ? tree.activeWorktree : null))
  const label = computed(() => {
    if (worktree.value?.publicId && tree.branch) return `${worktree.value.publicId} · ${tree.branch}`
    return tree.branch ?? tree.contextLabel
  })
  const title = computed(() => (worktree.value ? `${worktree.value.title}\n${tree.activeRoot}` : tree.activeRoot))
  return { label, title }
}
