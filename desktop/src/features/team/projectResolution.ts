import { t } from '../../i18n'
import type { Project } from '../projects/projectsApi'

export function askProjectNotice(): string {
  return t('team.projectResolution.askProject')
}

export function noProjectNotice(): string {
  return t('team.projectResolution.noProject')
}

export type Resolution =
  | { kind: 'project'; project: Project }
  | { kind: 'ask' }
  | { kind: 'no-project' }

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

function isCited(text: string, name: string): boolean {
  return new RegExp(`(?<!\\p{L})${escapeRegExp(name)}(?!\\p{L})`, 'iu').test(text)
}

function hasLongerCitedName(project: Project, cited: readonly Project[]): boolean {
  const name = project.name.toLowerCase()
  return cited.some((other) => {
    const otherName = other.name.toLowerCase()
    return otherName !== name && otherName.includes(name)
  })
}

function citedProjects(text: string, projects: readonly Project[]): Project[] {
  const cited = projects.filter((project) => isCited(text, project.name))
  return cited.filter((project) => !hasLongerCitedName(project, cited))
}

function mostRecent(projects: readonly Project[]): Project | undefined {
  return projects
    .filter((project) => project.lastActivityAt !== null)
    .sort((a, b) => (b.lastActivityAt ?? 0) - (a.lastActivityAt ?? 0))[0]
}

export function resolveProject(
  text: string,
  projects: readonly Project[],
  selectedId: number | null,
): Resolution {
  const cited = citedProjects(text, projects)
  // Citar outro projeto de passagem ("preencha no vokia") não tira o pedido do projeto aberto; o agente resolve o alvo.
  const citedSelected = cited.find((project) => project.id === selectedId)
  if (cited.length > 1 && citedSelected === undefined) {
    return { kind: 'ask' }
  }
  const [firstCited] = cited
  const citedProject = citedSelected ?? firstCited
  if (projects.length === 0) {
    return { kind: 'no-project' }
  }
  const chosen =
    citedProject ??
    projects.find((project) => project.pinned) ??
    projects.find((project) => project.id === selectedId) ??
    mostRecent(projects) ??
    (projects.length === 1 ? projects[0] : undefined)
  return chosen === undefined ? { kind: 'ask' } : { kind: 'project', project: chosen }
}
