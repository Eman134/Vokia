import { ref } from 'vue'
import type { WorkspaceDiffLine } from '../../workspaceTree/workspaceTreeApi'
import { causeMessage } from './diffStyle'

// Linhas exibidas no painel de diff, venham das mudanças locais ou de um commit do histórico.
export function useDiffViewer() {
  const lines = ref<WorkspaceDiffLine[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function show(load: () => Promise<WorkspaceDiffLine[]>): Promise<void> {
    loading.value = true
    error.value = null
    try {
      lines.value = await load()
    } catch (cause) {
      error.value = causeMessage(cause)
      lines.value = []
    } finally {
      loading.value = false
    }
  }

  function clear(): void {
    lines.value = []
  }

  return { lines, loading, error, show, clear }
}

export type DiffViewer = ReturnType<typeof useDiffViewer>
