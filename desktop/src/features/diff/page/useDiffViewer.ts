import { ref } from 'vue'
import type { WorkspaceDiffLine } from '../../workspaceTree/workspaceTreeApi'
import { causeMessage } from './diffStyle'

const sameLines = (current: WorkspaceDiffLine[], next: WorkspaceDiffLine[]) => JSON.stringify(current) === JSON.stringify(next)

// Linhas exibidas no painel de diff, venham das mudanças locais ou de um commit do histórico.
export function useDiffViewer() {
  const lines = ref<WorkspaceDiffLine[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  let shownKey: string | null = null
  let showSeq = 0

  // `key` identifica o conteúdo: reler o que já está na tela mantém as linhas e a rolagem até a resposta chegar.
  // O carregando só aparece para outro conteúdo, e a resposta superada por um pedido mais novo é descartada.
  async function show(key: string, load: () => Promise<WorkspaceDiffLine[]>): Promise<void> {
    const seq = ++showSeq
    loading.value = key !== shownKey
    let nextLines: WorkspaceDiffLine[] = []
    let nextError: string | null = null
    try {
      nextLines = await load()
    } catch (cause) {
      nextError = causeMessage(cause)
    }
    if (seq !== showSeq) return
    loading.value = false
    // Uma falha pontual na releitura não tira da tela o diff que já estava lá.
    if (nextError && key === shownKey && lines.value.length > 0) return
    if (!sameLines(lines.value, nextLines)) lines.value = nextLines
    error.value = nextError
    shownKey = key
  }

  function clear(): void {
    showSeq += 1
    shownKey = null
    lines.value = []
    error.value = null
    loading.value = false
  }

  return { lines, loading, error, show, clear }
}

export type DiffViewer = ReturnType<typeof useDiffViewer>
