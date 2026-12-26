import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { archiveChannel, createChannel, deleteChannel, listChannels, updateChannel, type Channel } from './channelsApi'
import type { Agent } from '../team/events'
import { useProjects } from '../projects/useProjects'
import { useProjectScopedLoad } from '../projects/useProjectScopedLoad'

export const useChannels = defineStore('channels', () => {
  const allChannels = ref<Channel[]>([])
  const channels = computed(() => allChannels.value.filter((channel) => !channel.archivedAt))
  const archivedChannels = computed(() => allChannels.value.filter((channel) => Boolean(channel.archivedAt)))
  const loadError = ref<string | null>(null)
  const projects = useProjects()

  function findById(id: number): Channel | undefined {
    return allChannels.value.find((channel) => channel.id === id)
  }

  const load = useProjectScopedLoad(
    async (projectId, isCurrent) => {
      allChannels.value = []
      loadError.value = null
      if (projectId === undefined) return
      try {
        const listed = await listChannels(projectId)
        if (isCurrent()) allChannels.value = listed
      } catch (error) {
        if (isCurrent()) loadError.value = String(error)
      }
    },
    { immediate: true },
  )

  async function create(name: string, members: readonly Agent[], instructions = ''): Promise<Channel> {
    const projectId = requireProject()
    const channel = await createChannel(projectId, name, members, instructions)
    allChannels.value = [...allChannels.value, channel]
    return channel
  }

  async function update(id: number, name: string, members: readonly Agent[], instructions = ''): Promise<Channel> {
    const projectId = requireProject()
    const updated = await updateChannel(projectId, id, name, members, instructions)
    allChannels.value = allChannels.value.map((channel) => (channel.id === id ? updated : channel))
    return updated
  }

  async function setArchived(id: number, archived: boolean): Promise<Channel> {
    const projectId = requireProject()
    const updated = await archiveChannel(projectId, id, archived)
    allChannels.value = allChannels.value.map((channel) => (channel.id === id ? updated : channel))
    return updated
  }

  async function remove(id: number): Promise<void> {
    const projectId = requireProject()
    await deleteChannel(projectId, id)
    allChannels.value = allChannels.value.filter((channel) => channel.id !== id)
  }

  function requireProject(): number {
    const projectId = projects.selected?.id
    if (projectId === undefined) {
      throw new Error(t('channels.noProject'))
    }
    return projectId
  }

  return {
    allChannels,
    channels,
    archivedChannels,
    findById,
    loadError,
    load,
    create,
    update,
    setArchived,
    remove,
  }
})
