import { invoke } from '@tauri-apps/api/core'

export type ConversationKind = 'channel' | 'thread' | 'room'

export interface ConversationRef {
  projectId: number | null
  kind: ConversationKind
  /** Id do canal ("0" é #geral), do card da thread ou da conversa sem card. */
  reference: string
}

export interface UnreadConversation extends ConversationRef {
  count: number
  lastMessageAt: number
  channelName?: string
}

export function listUnread(): Promise<UnreadConversation[]> {
  return invoke('list_unread', { args: {} })
}

export function markConversationRead(conversation: ConversationRef): Promise<void> {
  return invoke('mark_conversation_read', { args: conversation })
}
