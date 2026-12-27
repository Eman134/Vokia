import { ref, watch } from 'vue'
import { listChannels } from './channelsApi'
import { GENERAL_CHANNEL_ID } from './channelRouting'

export interface ChannelReference {
  projectId: number
  channelId: number
}

const keyOf = ({ projectId, channelId }: ChannelReference): string => `${projectId}:${channelId}`

// `useChannels` só conhece os canais do projeto aberto; aqui ficam os nomes dos canais citados de outros projetos.
export function useForeignChannelNames(references: () => readonly ChannelReference[]) {
  const names = ref<Record<string, string>>({})

  async function loadProject(projectId: number): Promise<void> {
    const listed = await listChannels(projectId)
    names.value = { ...names.value, ...Object.fromEntries(listed.map(({ id, name }) => [keyOf({ projectId, channelId: id }), name])) }
  }

  watch(
    () => [...new Set(references().filter(({ channelId }) => channelId !== GENERAL_CHANNEL_ID).map(keyOf))].sort().join(),
    (keys) => {
      const projectIds = new Set(keys.split(',').filter(Boolean).map((key) => Number(key.split(':')[0])))
      for (const projectId of projectIds) {
        loadProject(projectId).catch((error) => console.warn('[channels] falha ao buscar os canais do projeto', projectId, error))
      }
    },
    { immediate: true },
  )

  return { nameOf: (reference: ChannelReference): string | undefined => names.value[keyOf(reference)] }
}
