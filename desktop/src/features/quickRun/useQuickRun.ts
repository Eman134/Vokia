import { ref } from 'vue'
import { defineStore } from 'pinia'
import {
  discardQuickRun,
  listQuickRuns,
  mergeQuickRun,
  promoteQuickRun,
  startQuickRun,
  type QuickRunRecord,
  type QuickRunStartArgs,
} from './quickRunApi'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import { useNavigation } from '../../shell/useNavigation'
import { useOpenTarget } from '../sidePanel/useOpenTarget'

export const useQuickRun = defineStore('quick-run', () => {
  const isOpen = ref(false)
  const initialPrompt = ref('')
  const runs = ref<QuickRunRecord[]>([])
  const busy = ref(false)
  const error = ref<string | null>(null)

  const projects = useProjects()
  const feed = useFeed()
  const navigation = useNavigation()
  const openTarget = useOpenTarget()

  function open(prompt = ''): void {
    initialPrompt.value = prompt
    error.value = null
    isOpen.value = true
    void refresh()
  }

  function close(): void {
    isOpen.value = false
  }

  function toggle(): void {
    if (isOpen.value) close()
    else open()
  }

  async function refresh(): Promise<void> {
    const project = projects.selected
    if (!project) {
      runs.value = []
      return
    }
    try {
      runs.value = await listQuickRuns(project.id)
    } catch {
      runs.value = []
    }
  }

  async function launch(args: QuickRunStartArgs): Promise<QuickRunRecord | null> {
    busy.value = true
    error.value = null
    try {
      const result = await startQuickRun(args)
      await refresh()
      isOpen.value = false
      feed.showScreen({ kind: 'thread', itemId: result.quickRun.id })
      navigation.openConversation()
      return result.quickRun
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
      return null
    } finally {
      busy.value = false
    }
  }

  async function promote(projectId: number, quickId: string): Promise<string | null> {
    busy.value = true
    error.value = null
    try {
      const card = await promoteQuickRun(projectId, quickId)
      await refresh()
      navigation.openCard(card.id)
      return card.id
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
      return null
    } finally {
      busy.value = false
    }
  }

  async function discard(projectId: number, quickId: string): Promise<void> {
    busy.value = true
    error.value = null
    try {
      await discardQuickRun(projectId, quickId)
      await refresh()
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      busy.value = false
    }
  }

  async function merge(projectId: number, quickId: string): Promise<void> {
    busy.value = true
    error.value = null
    try {
      await mergeQuickRun(projectId, quickId)
      await refresh()
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      busy.value = false
    }
  }

  function openDiff(run: QuickRunRecord, event?: MouseEvent): void {
    isOpen.value = false
    openTarget.diff({ rootPath: run.worktreePath, baseRef: run.baseRef }, event)
  }

  return {
    isOpen,
    initialPrompt,
    runs,
    busy,
    error,
    open,
    close,
    toggle,
    refresh,
    launch,
    promote,
    discard,
    merge,
    openDiff,
  }
})
