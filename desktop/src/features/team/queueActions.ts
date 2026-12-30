import type { Ref } from 'vue'
import { t } from '../../i18n'
import type { Attachment } from '../attachments/attachmentsApi'
import { GENERAL_CHANNEL_ID } from '../channels/channelRouting'
import { moveQueuedRequest, removeQueuedRequest, updateQueuedRequest } from './queueApi'
import type { createRequestQueueRunner, QueuedRequest, QueueMove, QueueMoveScope } from './requestQueueRunner'

interface QueueActionDeps {
  queue: Ref<QueuedRequest[]>
  runner: ReturnType<typeof createRequestQueueRunner>
  pushError: (message: string) => void
}

function sameMoveScope(a: QueuedRequest, b: QueuedRequest, scope: QueueMoveScope): boolean {
  if (a.projectId !== b.projectId) return false
  if (scope === 'project') return true
  if (a.itemId !== undefined) return b.itemId === a.itemId
  return b.itemId === undefined && (b.channelId ?? GENERAL_CHANNEL_ID) === (a.channelId ?? GENERAL_CHANNEL_ID)
}

// Alterações do usuário em pedidos que ainda esperam na fila; o que já está saindo não muda.
export function createQueueActions({ queue, runner, pushError }: QueueActionDeps) {
  function startEdit(id: number): boolean {
    if (runner.isInFlight(id)) return false
    const target = queue.value.find((request) => request.id === id)
    if (target === undefined) return false
    for (const request of queue.value) {
      request.editing = request.id === id
    }
    runner.drain()
    return true
  }

  function saveEdit(
    id: number,
    text: string,
    attachments?: string[],
    attachmentItems?: Attachment[],
  ): boolean {
    if (runner.isInFlight(id)) return false
    const target = queue.value.find((request) => request.id === id)
    if (target === undefined) return false
    const nextAttachments = attachments ?? target.attachments
    if (text.trim() === '' && nextAttachments.length === 0) {
      return false
    }
    target.text = text
    if (attachments !== undefined) {
      target.attachments = [...attachments]
      target.attachmentItems = attachmentItems ? [...attachmentItems] : undefined
    }
    target.editing = false
    void updateQueuedRequest(id, text, attachments).catch((error) => {
      pushError(t('team.requests.saveEditError', { error: String(error) }))
    })
    runner.drain()
    return true
  }

  function cancelEdit(id: number): void {
    if (runner.isInFlight(id)) return
    const target = queue.value.find((request) => request.id === id)
    if (target !== undefined) target.editing = false
    runner.drain()
  }

  function findMoveNeighbor(index: number, move: QueueMove, scope: QueueMoveScope): number {
    const moved = queue.value[index]!
    const step = move === 'up' ? -1 : 1
    for (let cursor = index + step; cursor >= 0 && cursor < queue.value.length; cursor += step) {
      const candidate = queue.value[cursor]!
      if (!runner.isInFlight(candidate.id) && sameMoveScope(moved, candidate, scope)) {
        return cursor
      }
    }
    return -1
  }

  function moveQueued(id: number, move: QueueMove, scope: QueueMoveScope = 'project'): void {
    if (runner.isInFlight(id)) return
    const index = queue.value.findIndex((request) => request.id === id)
    if (index === -1) return
    const neighbor = findMoveNeighbor(index, move, scope)
    if (neighbor !== -1) {
      const moved = queue.value[index]!
      queue.value[index] = queue.value[neighbor]!
      queue.value[neighbor] = moved
      void moveQueuedRequest(id, move, scope).catch((error) => {
        pushError(t('team.requests.reorderError', { error: String(error) }))
      })
    }
    runner.drain()
  }

  function removeQueued(id: number): void {
    if (runner.isInFlight(id)) return
    const index = queue.value.findIndex((request) => request.id === id)
    if (index !== -1) {
      const cancelled = queue.value[index]
      if (cancelled?.onSettled !== undefined) {
        const settle = cancelled.onSettled
        runner.runCallback(() => settle('cancelled'))
      }
      queue.value.splice(index, 1)
      void removeQueuedRequest(id).catch((error) => {
        pushError(t('team.requests.removeQueueError', { error: String(error) }))
      })
    }
    runner.drain()
  }

  function cancelForItem(projectId: number, itemId: string): boolean {
    const matching = queue.value.filter(
      (request) => request.projectId === projectId && request.itemId === itemId && !runner.isInFlight(request.id),
    )
    for (const request of matching) removeQueued(request.id)
    return matching.length > 0
  }

  return { startEdit, saveEdit, cancelEdit, moveQueued, removeQueued, cancelForItem }
}
