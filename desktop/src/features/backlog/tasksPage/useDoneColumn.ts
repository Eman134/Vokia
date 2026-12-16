import { ref, watch } from 'vue'
import { useProjects } from '../../projects/useProjects'
import { readDoneCollapsed, writeDoneCollapsed } from '../doneGrouping'

// A coluna Done recolhida é lembrada por projeto; "anteriores" e "ver todos" voltam ao padrão na troca de projeto.
export function useDoneColumn() {
  const projects = useProjects()
  const readCollapsed = (projectId: number | undefined) => (projectId !== undefined ? readDoneCollapsed(projectId) : false)
  const collapsed = ref(readCollapsed(projects.selected?.id))
  const olderOpen = ref(false)
  const showAll = ref(false)

  function toggleCollapsed(): void {
    collapsed.value = !collapsed.value
    const projectId = projects.selected?.id
    if (projectId !== undefined) writeDoneCollapsed(projectId, collapsed.value)
  }

  watch(
    () => projects.selected?.id,
    (projectId) => {
      collapsed.value = readCollapsed(projectId)
      olderOpen.value = false
      showAll.value = false
    },
  )

  return { collapsed, olderOpen, showAll, toggleCollapsed }
}

export type DoneColumnState = ReturnType<typeof useDoneColumn>
