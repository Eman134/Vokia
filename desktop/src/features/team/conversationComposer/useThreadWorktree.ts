import { computed, shallowReactive } from 'vue'
import { useProjects } from '../../projects/useProjects'
import type { SelectedGitRef } from '../../workHub/ephemeral/gitRefs'
import { composerDraftKey } from '../useConversationDrafts'
import { useFeed } from '../useFeed'

// Vive fora do componente: voltar a uma conversa mostra o worktree que ela usa.
const choices = shallowReactive(new Map<string, SelectedGitRef | null>())

export function useThreadWorktree() {
  const projects = useProjects()
  const feed = useFeed()
  const key = computed(() => composerDraftKey('conversation', projects.selected?.id, feed.screen))
  return computed({
    get: () => choices.get(key.value) ?? null,
    set: (value: SelectedGitRef | null) => choices.set(key.value, value),
  })
}
