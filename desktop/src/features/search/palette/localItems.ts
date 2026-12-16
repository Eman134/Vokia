import { t } from '../../../i18n'
import type { useProjects } from '../../projects/useProjects'
import type { useRoster } from '../../team/useRoster'
import { highlightMatch, matchesTokens } from './queryMatching'
import type { PaletteItem } from './paletteTypes'

const PROJECTS_WITHOUT_QUERY = 5

type Project = ReturnType<typeof useProjects>['projects'][number]
type Agent = ReturnType<typeof useRoster>['agents'][number]

function projectItem(project: Project, tokens: readonly string[] | null): PaletteItem {
  const detail = project.description || project.path
  return {
    key: `project:${project.id}`,
    group: 'projects',
    badge: project.selected ? t('search.badges.activeProject') : t('search.badges.project'),
    title: project.name,
    subtitle: detail,
    snippet: tokens ? highlightMatch(detail, tokens) : undefined,
    target: { kind: 'project', projectId: project.id },
  }
}

// Sem termo mostra os primeiros projetos como atalho; com termo, filtra todos.
export function localProjectItems(list: readonly Project[], tokens: readonly string[] | null): PaletteItem[] {
  if (!tokens) return list.slice(0, PROJECTS_WITHOUT_QUERY).map((project) => projectItem(project, null))
  return list
    .filter((project) => matchesTokens(`${project.name} ${project.description} ${project.path} ${project.originRepo ?? ''}`, tokens))
    .map((project) => projectItem(project, tokens))
}

export function localAgentItems(agents: readonly Agent[], tokens: readonly string[]): PaletteItem[] {
  return agents
    .filter((agent) => matchesTokens(`${agent.name} ${agent.id} ${agent.role} ${agent.cli} ${agent.model}`, tokens))
    .map((agent) => ({
      key: `agent:${agent.id}`,
      group: 'agents',
      badge: t('search.badges.agent'),
      title: agent.name,
      subtitle: `${agent.role} · ${agent.cli}`,
      snippet: highlightMatch(`${agent.role} · ${agent.cli} (${agent.model})`, tokens),
      target: { kind: 'agent', agentId: agent.id },
    }))
}
