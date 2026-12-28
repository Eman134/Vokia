import type { Agent } from '../../events'

interface CallTargetBase {
  agent: Agent
  // Onde os pedidos aparecem (#canal, thread, protótipo), para o usuário saber com quem e onde está falando.
  place: string
}

export interface ConversationCallTarget extends CallTargetBase {
  kind: 'conversation'
  projectId: number
  channelId: number | null
  itemId: string | null
}

export interface PrototypeCallTarget extends CallTargetBase {
  kind: 'prototype'
  projectId: number
  channelId: number
  documentId: string
  title: string
  // undefined: a thread do protótipo é resolvida no primeiro pedido; null: o pedido fica no canal.
  itemId?: string | null
  originItemId?: string | null
  originRoomId?: string | null
  // Sala de origem resolvida no primeiro pedido.
  roomId?: string | null
}

export interface RoomCallTarget extends CallTargetBase {
  kind: 'room'
  roomId: string
  cwd: string | null
}

// Fixado ao iniciar: navegar ou citar outro projeto em voz alta não muda o destino dos pedidos.
export type VoiceCallTarget = ConversationCallTarget | PrototypeCallTarget | RoomCallTarget
