import { invoke } from '@tauri-apps/api/core'
import type { Agent } from '../team/events'

const LIST_CHANNELS_COMMAND = 'list_channels'
const CREATE_CHANNEL_COMMAND = 'create_channel'
const UPDATE_CHANNEL_COMMAND = 'update_channel'
const DELETE_CHANNEL_COMMAND = 'delete_channel'
const ARCHIVE_CHANNEL_COMMAND = 'archive_channel'

export interface Channel {
  id: number
  projectId: number
  name: string
  members: Agent[]
  instructions?: string
  teamId?: string | null
  archivedAt?: number | null
  createdAt: number
}

export function listChannels(projectId: number): Promise<Channel[]> {
  return invoke<Channel[]>(LIST_CHANNELS_COMMAND, { projectId })
}

export function createChannel(
  projectId: number,
  name: string,
  members: readonly Agent[],
  instructions = '',
): Promise<Channel> {
  return invoke<Channel>(CREATE_CHANNEL_COMMAND, { projectId, name, members, instructions })
}

export function updateChannel(
  projectId: number,
  id: number,
  name: string,
  members: readonly Agent[],
  instructions = '',
): Promise<Channel> {
  return invoke<Channel>(UPDATE_CHANNEL_COMMAND, { projectId, id, name, members, instructions })
}

export function deleteChannel(projectId: number, id: number): Promise<void> {
  return invoke<void>(DELETE_CHANNEL_COMMAND, { projectId, id })
}

export function archiveChannel(projectId: number, id: number, archived: boolean): Promise<Channel> {
  return invoke<Channel>(ARCHIVE_CHANNEL_COMMAND, { projectId, id, archived })
}
