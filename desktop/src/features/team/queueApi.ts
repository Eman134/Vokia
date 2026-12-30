import { invoke } from '@tauri-apps/api/core'
import type { Attachment } from '../attachments/attachmentsApi'
import type { Agent } from './events'

const LIST_QUEUED_REQUESTS_COMMAND = 'list_queued_requests'
const ENQUEUE_QUEUED_REQUEST_COMMAND = 'enqueue_queued_request'
const UPDATE_QUEUED_REQUEST_COMMAND = 'update_queued_request'
const MOVE_QUEUED_REQUEST_COMMAND = 'move_queued_request'
const REMOVE_QUEUED_REQUEST_COMMAND = 'remove_queued_request'

export interface QueuedRequestRecord {
  id: number
  projectId: number
  to: Agent
  text: string
  channelId: number | null
  itemId: string | null
  attachments: string[]
  attachmentItems?: Attachment[]
  position: number
  userAuthored: boolean
  worktreePath: string | null
}

export function listQueuedRequests(): Promise<QueuedRequestRecord[]> {
  return invoke<QueuedRequestRecord[]>(LIST_QUEUED_REQUESTS_COMMAND)
}

export function enqueueQueuedRequest(params: {
  projectId: number
  to: Agent
  text: string
  channelId?: number
  itemId?: string
  attachments?: string[]
  userAuthored?: boolean
  worktreePath?: string
}): Promise<QueuedRequestRecord> {
  return invoke<QueuedRequestRecord>(ENQUEUE_QUEUED_REQUEST_COMMAND, params)
}

export function updateQueuedRequest(
  id: number,
  text: string,
  attachments?: string[],
): Promise<boolean> {
  return invoke<boolean>(UPDATE_QUEUED_REQUEST_COMMAND, {
    id,
    text,
    ...(attachments !== undefined ? { attachments } : {}),
  })
}

export function moveQueuedRequest(
  id: number,
  direction: 'up' | 'down',
  scope: 'project' | 'conversation' = 'project',
): Promise<boolean> {
  return invoke<boolean>(MOVE_QUEUED_REQUEST_COMMAND, { id, direction, scope })
}

export function removeQueuedRequest(id: number): Promise<boolean> {
  return invoke<boolean>(REMOVE_QUEUED_REQUEST_COMMAND, { id })
}
