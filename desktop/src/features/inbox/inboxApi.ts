import { invoke } from '@tauri-apps/api/core'

const ACK_INBOX_ITEM_COMMAND = 'ack_inbox_item'
const LIST_INBOX_ACKS_COMMAND = 'list_inbox_acks'

export type InboxAckKind = 'review' | 'error'

export interface InboxAck {
  projectId: number
  kind: InboxAckKind
  reference: string
  detail: string
  ackedAt: number
}

export interface InboxAckTarget {
  projectId: number
  kind: InboxAckKind
  reference: string
  detail?: string
}

export function listInboxAcks(): Promise<InboxAck[]> {
  return invoke<InboxAck[]>(LIST_INBOX_ACKS_COMMAND, { projectId: null })
}

export function ackInboxItem(target: InboxAckTarget): Promise<void> {
  return invoke<void>(ACK_INBOX_ITEM_COMMAND, {
    projectId: target.projectId,
    kind: target.kind,
    reference: target.reference,
    detail: target.detail ?? '',
  })
}
