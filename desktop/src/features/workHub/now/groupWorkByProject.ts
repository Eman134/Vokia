import type { GlobalWorkItem } from './useGlobalWork'

export interface GlobalWorkGroup {
  key: string
  project: GlobalWorkItem['project']
  needsYou: GlobalWorkItem[]
  running: GlobalWorkItem[]
}

const NO_PROJECT_KEY = 'none'

// Projetos na ordem em que aparecem, começando pelos que esperam o usuário; os itens sem projeto ficam por último.
export function groupWorkByProject(needsYou: GlobalWorkItem[], running: GlobalWorkItem[]): GlobalWorkGroup[] {
  const groups = new Map<string, GlobalWorkGroup>()

  function groupOf({ project }: GlobalWorkItem): GlobalWorkGroup {
    const key = project ? String(project.id) : NO_PROJECT_KEY
    const group = groups.get(key) ?? { key, project, needsYou: [], running: [] }
    groups.set(key, group)
    return group
  }

  for (const item of needsYou) groupOf(item).needsYou.push(item)
  for (const item of running) groupOf(item).running.push(item)

  const all = [...groups.values()]
  return [...all.filter((group) => group.project), ...all.filter((group) => !group.project)]
}
