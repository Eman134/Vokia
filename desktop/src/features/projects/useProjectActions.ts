import { ref } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { useConsole } from '../console/useConsole'
import { PROJECTS_SECTION_TITLE } from '../settings/configuracoesSample'
import { useFeed } from '../team/useFeed'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import type { Project } from './projectsApi'
import { useProjects } from './useProjects'

// Ações do menu de cada projeto na sidebar. Falha aparece na conversa, onde o usuário já olha os erros.
export function useProjectActions() {
  const projects = useProjects()
  const navigation = useNavigation()
  const workspaceTree = useWorkspaceTree()
  const consoleStore = useConsole()
  const feed = useFeed()
  const busy = ref(false)

  async function run(action: () => Promise<void>): Promise<void> {
    if (busy.value) return
    busy.value = true
    try {
      await action()
    } catch (error) {
      feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
    } finally {
      busy.value = false
    }
  }

  function canPin(project: Project): boolean {
    return projects.projects.length > 1 && project.path.trim() !== ''
  }

  function togglePin(project: Project): Promise<void> {
    return run(() => projects.pin(project.pinned ? null : project.id))
  }

  function openFiles(project: Project): Promise<void> {
    return run(async () => {
      if (projects.selected?.id !== project.id) await projects.select(project.id)
      if (!workspaceTree.visible) workspaceTree.toggleOpen()
    })
  }

  function openSettings(): void {
    navigation.openSettingsSection(PROJECTS_SECTION_TITLE)
  }

  function remove(project: Project): Promise<void> {
    return run(async () => {
      await projects.remove(project.id)
      consoleStore.forgetProject(project.id)
      if (project.selected) await feed.restoreHistory()
    })
  }

  return { busy, canPin, togglePin, openFiles, openSettings, remove }
}
