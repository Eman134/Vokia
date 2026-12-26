import { channelOf } from '../../../channels/channelRouting'
import { useChannels } from '../../../channels/useChannels'
import { useEphemeral } from '../../../workHub/ephemeral/useEphemeral'
import { useFeed } from '../../useFeed'

export interface CallReply {
  text: string
  time: number
  isError: boolean
}

// Conversa em que as respostas chegam: a sala, a thread do card ou o canal.
export interface ReplyScope {
  agent: string
  roomId?: string
  itemId?: string | null
  channelId?: number | null
}

// Respostas ao usuário na conversa da chamada, da mais antiga à mais nova.
export function useCallReplies() {
  const feed = useFeed()
  const channels = useChannels()
  const ephemeral = useEphemeral()

  function roomReplies(roomId: string): CallReply[] {
    return (ephemeral.messagesByRoom[roomId] ?? [])
      .filter((message) => message.fromAgent !== 'user')
      .map((message) => ({ text: message.text, time: message.createdAt, isError: false }))
  }

  function projectReplies(scope: ReplyScope): CallReply[] {
    return feed.feed.flatMap((entry) => {
      if (entry.type !== 'message' || entry.from !== scope.agent || entry.to !== 'user') return []
      const sameConversation = scope.itemId
        ? entry.itemId === scope.itemId
        : !entry.itemId && channelOf(entry, channels.channels) === scope.channelId
      return sameConversation ? [{ text: entry.text, time: entry.time, isError: entry.isError === true }] : []
    })
  }

  function repliesBetween(scope: ReplyScope, after: number, before = Number.POSITIVE_INFINITY): CallReply[] {
    const replies = scope.roomId ? roomReplies(scope.roomId) : projectReplies(scope)
    return replies.filter((reply) => reply.time > after && reply.time < before)
  }

  return { repliesBetween }
}
