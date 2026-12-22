import { i18n } from '../../i18n'
import { deleteBacklogItem, fetchBacklog, saveBacklogItem, stopTaskRun } from '../backlog/backlogApi'
import { useBacklog } from '../backlog/useBacklog'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'

export interface ThreadActionTarget {
  projectId: number
  itemId: string
  title: string
  subthreadIds?: string[]
}

export function useThreadActions() {
  const backlog = useBacklog()
  const feed = useFeed()
  const requests = useRequests()

  async function stopThreadAgents(target: Pick<ThreadActionTarget, 'projectId' | 'itemId' | 'subthreadIds'>): Promise<void> {
    const ids = [target.itemId, ...(target.subthreadIds ?? [])]
    for (const id of ids) {
      requests.cancelForItem(target.projectId, id)
    }
    for (const id of ids) {
      await stopTaskRun(target.projectId, id)
    }
  }

  async function renameThread(target: ThreadActionTarget, nextTitle: string): Promise<boolean> {
    const trimmed = nextTitle.trim()
    if (!trimmed || trimmed === target.title.trim()) return false

    const isLoadedProject = backlog.loadedProjectId === target.projectId
    const localItem = isLoadedProject
      ? backlog.items.find((item) => item.id === target.itemId)
      : undefined

    const sourceItem =
      localItem ??
      (await fetchBacklog(target.projectId)).items.find((item) => item.id === target.itemId)

    if (!sourceItem) {
      throw new Error(`Item not found: ${target.itemId}`)
    }

    const updated = { ...JSON.parse(JSON.stringify(sourceItem)), title: trimmed }
    await saveBacklogItem(target.projectId, updated)

    if (localItem) {
      localItem.title = trimmed
    }
    return true
  }

  async function deleteThread(target: ThreadActionTarget): Promise<void> {
    await stopThreadAgents(target)
    await deleteBacklogItem(target.projectId, target.itemId, false)

    if (backlog.loadedProjectId === target.projectId) {
      backlog.items = backlog.items.filter((item) => item.id !== target.itemId)
      if (backlog.openId === target.itemId) {
        backlog.close()
      }
    }

    if (feed.screen.kind === 'thread' && feed.screen.itemId === target.itemId) {
      feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
    }

    feed.notify(i18n.global.t('team.threads.deleteSuccess', { title: target.title }))
  }

  return {
    stopThreadAgents,
    renameThread,
    deleteThread,
  }
}
