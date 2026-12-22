import { onMounted, onUnmounted } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { useAwake, type AwakeMode } from '../features/awake/useAwake'
import { useProjects } from '../features/projects/useProjects'
import { useFeed } from '../features/team/useFeed'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import type { AppPage } from './railNav'
import { useNavigation } from './useNavigation'

const TRAY_ACTION_EVENT = 'tray:action'
const TERMINALS_TARGET = 'terminais'

type TrayAction =
  | { kind: 'page'; page: AppPage | typeof TERMINALS_TARGET }
  | { kind: 'project'; projectId: number }
  | { kind: 'thread'; projectId: number; itemId: string }
  | { kind: 'awake'; mode: AwakeMode; minutes: number | null }

export function useTrayActions(): void {
  const navigation = useNavigation()
  const projects = useProjects()
  const feed = useFeed()
  const awake = useAwake()
  const ptyTerminals = usePtyTerminals()
  let unlisten: UnlistenFn | null = null

  async function selectProject(projectId: number): Promise<boolean> {
    if (projects.selected?.id !== projectId) await projects.select(projectId)
    return projects.selected?.id === projectId
  }

  async function run(action: TrayAction): Promise<void> {
    if (action.kind === 'awake') {
      awake.setMode(action.mode, action.minutes ?? undefined)
      return
    }
    if (navigation.page === 'onboarding') return
    if (action.kind === 'page') {
      if (action.page !== TERMINALS_TARGET) navigation.goTo(action.page)
      else if (!ptyTerminals.workspaceOpen) ptyTerminals.toggleWorkspace()
      return
    }
    if (action.kind === 'project') {
      const project = projects.projects.find((candidate) => candidate.id === action.projectId)
      if (project) await navigation.enterProject(project)
      return
    }
    if (!(await selectProject(action.projectId))) return
    feed.showScreen({ kind: 'thread', itemId: action.itemId })
    navigation.openConversation()
  }

  onMounted(async () => {
    try {
      unlisten = await listen<TrayAction>(TRAY_ACTION_EVENT, (event) => {
        void run(event.payload)
      })
    } catch {
      // Sem runtime Tauri (ex.: prévia no navegador), não há bandeja.
    }
  })

  onUnmounted(() => {
    unlisten?.()
    unlisten = null
  })
}
