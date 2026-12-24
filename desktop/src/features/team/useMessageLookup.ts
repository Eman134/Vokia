import type { MessageLookup } from './messageRef'
import { useFeed } from './useFeed'

// Procura só quando o texto traz uma referência: as demais mensagens não dependem do feed para renderizar.
export function useMessageLookup(): MessageLookup {
  const feed = useFeed()
  return (time) => {
    const entry = feed.feed.find((candidate) => candidate.type === 'message' && candidate.time === time)
    return entry?.type === 'message' ? entry : null
  }
}
