import { useNavigation } from '../../shell/useNavigation'
import { useBacklog } from '../backlog/useBacklog'
import { useFeed } from './useFeed'

export interface QueueCard {
  id: string
  label: string
  title: string
}

// Resolve o card de um pedido na fila e abre a conversa dele: quem enfileira vários cards precisa ver de qual é cada pedido.
export function useQueueCard() {
  const backlog = useBacklog()
  const feed = useFeed()
  const navigation = useNavigation()

  function cardOf(itemId: string | undefined): QueueCard | null {
    if (itemId === undefined) return null
    const item = backlog.items.find((candidate) => candidate.id === itemId)
    return { id: itemId, label: item?.publicId ?? itemId, title: item?.title ?? '' }
  }

  function open(itemId: string): void {
    feed.showScreen({ kind: 'thread', itemId })
    navigation.openConversation()
  }

  return { cardOf, open }
}
