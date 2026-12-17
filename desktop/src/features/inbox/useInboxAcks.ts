import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ackInboxItem, listInboxAcks, type InboxAckKind, type InboxAckTarget } from './inboxApi'

function ackKey(projectId: number, kind: InboxAckKind, reference: string, detail = ''): string {
  return `${projectId}|${kind}|${reference}|${detail}`
}

export const useInboxAcks = defineStore('inboxAcks', () => {
  const keys = ref<Set<string>>(new Set())

  async function refresh(): Promise<void> {
    try {
      const acks = await listInboxAcks()
      keys.value = new Set(acks.map((a) => ackKey(a.projectId, a.kind, a.reference, a.detail)))
    } catch {
      // Sem a lista, nada some da caixa de entrada: o pior caso é mostrar um item já marcado.
    }
  }

  function isAcked(projectId: number, kind: InboxAckKind, reference: string, detail = ''): boolean {
    return keys.value.has(ackKey(projectId, kind, reference, detail))
  }

  async function ack(target: InboxAckTarget): Promise<void> {
    const key = ackKey(target.projectId, target.kind, target.reference, target.detail)
    keys.value = new Set(keys.value).add(key)
    try {
      await ackInboxItem(target)
    } catch (error) {
      const rollback = new Set(keys.value)
      rollback.delete(key)
      keys.value = rollback
      throw error
    }
  }

  return { isAcked, ack, refresh }
})
