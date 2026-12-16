import { computed, ref, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { VokiaMessage } from '../events'
import { useFeed } from '../useFeed'
import { useRoster } from '../useRoster'
import { useChannels } from '../../channels/useChannels'

// Convites que o agente sugeriu para o canal da mensagem e que o usuário ainda não decidiu.
export function useChannelInvites(message: Ref<VokiaMessage>, invites: Ref<readonly string[]>) {
  const { t } = useI18n()
  const channels = useChannels()
  const feed = useFeed()
  const roster = useRoster()
  const dismissed = ref<Record<string, boolean>>({})

  const channel = computed(() => {
    const { channelId } = message.value
    if (typeof channelId !== 'number' || channelId <= 0) return null
    return channels.channels.find((candidate) => candidate.id === channelId) ?? null
  })

  const pending = computed(() => {
    const current = channel.value
    if (!current) return []
    return invites.value.filter(
      (id) => !dismissed.value[id] && !current.members.includes(id) && roster.profileOf(id) !== undefined,
    )
  })

  function dismiss(agentId: string): void {
    dismissed.value = { ...dismissed.value, [agentId]: true }
  }

  async function accept(agentId: string): Promise<void> {
    const current = channel.value
    if (!current) return
    dismiss(agentId)
    await channels.update(current.id, current.name, [...current.members, agentId])
    feed.notify(t('team.channelInvite.added', { name: roster.nameOf(agentId), channel: current.name }))
  }

  return { pending, accept, dismiss }
}
