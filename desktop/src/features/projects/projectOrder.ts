import type { Project } from './projectsApi'

// Fixado primeiro; depois, o de atividade mais recente.
export function sortProjects(projects: readonly Project[]): Project[] {
  return [...projects].sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
    const activityDiff = (b.lastActivityAt ?? 0) - (a.lastActivityAt ?? 0)
    return activityDiff !== 0 ? activityDiff : b.id - a.id
  })
}
