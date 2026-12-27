import { useProjects } from '../projects/useProjects'
import { useArtifacts } from './useArtifacts'

const PLAN_ID_PREFIX = 'plano-'

// Só afirma que um artefato foi removido quando a lista do projeto em questão já foi carregada; planos vivem no backlog e ficam de fora.
export function useArtifactPresence() {
  const artifacts = useArtifacts()
  const projects = useProjects()

  function isRemoved(id: string, projectId?: number | null): boolean {
    const targetProjectId = projectId ?? projects.selected?.id ?? null
    const ready = targetProjectId !== null && artifacts.loadedProjectId === targetProjectId
    return ready && !id.startsWith(PLAN_ID_PREFIX) && !artifacts.documents.some((document) => document.id === id)
  }

  return { isRemoved }
}
