import { computed } from 'vue'
import { useProjects } from '../projects/useProjects'
import { useArtifacts } from './useArtifacts'

const PLAN_ID_PREFIX = 'plano-'

// Só afirma que um artefato foi removido quando a lista do projeto aberto já foi carregada; planos vivem no backlog e ficam de fora.
export function useArtifactPresence() {
  const artifacts = useArtifacts()
  const projects = useProjects()
  const listReady = computed(() => projects.selected !== null && artifacts.loadedProjectId === projects.selected.id)

  function isRemoved(id: string): boolean {
    return listReady.value && !id.startsWith(PLAN_ID_PREFIX) && !artifacts.documents.some((document) => document.id === id)
  }

  return { isRemoved }
}
