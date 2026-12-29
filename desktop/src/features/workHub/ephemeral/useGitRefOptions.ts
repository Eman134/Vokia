import { computed, ref, watch } from 'vue'
import { fetchCardWorkspaceOptions, type CardWorkspaceOptions } from '../../backlog/cardWorkspaceApi'
import { useGitChangeSignals } from '../../workspaceTree/useGitChangeSignals'
import { buildGitRefs, isSameRef, reconcileSelection, type SelectedGitRef } from './gitRefs'

interface GitRefOptionsParams {
  projectId: () => number | null
  selection: () => SelectedGitRef | null
  select: (ref: SelectedGitRef | null) => void
}

// Mantém a lista do seletor e a escolha iguais ao git, que muda por fora do app e pelos agentes.
export function useGitRefOptions({ projectId, selection, select }: GitRefOptionsParams) {
  const options = ref<CardWorkspaceOptions | null>(null)
  const refs = computed(() => buildGitRefs(options.value))
  let latestRequest = 0

  async function refresh(): Promise<void> {
    const target = projectId()
    const request = ++latestRequest
    if (target === null) return
    let loaded: CardWorkspaceOptions
    try {
      loaded = await fetchCardWorkspaceOptions(target)
    } catch (error) {
      // A última lista boa continua valendo até a próxima atualização.
      console.error('falha ao listar branches e worktrees', error)
      return
    }
    if (request !== latestRequest) return
    options.value = loaded
    const next = reconcileSelection(selection(), refs.value)
    if (!isSameRef(next, selection())) select(next)
  }

  watch(
    projectId,
    (_project, previous) => {
      options.value = null
      // Na montagem a escolha que o dono do seletor guardou continua valendo.
      if (previous !== undefined) select(null)
      void refresh()
    },
    { immediate: true },
  )
  useGitChangeSignals(projectId, () => void refresh())

  return { options, refs, refresh }
}
