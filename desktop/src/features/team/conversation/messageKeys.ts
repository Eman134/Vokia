import type { FeedEntry, TimelineItem } from '../timeline'

// Mensagem não tem id próprio no feed: hora mais autor a identificam para destacar e rolar até ela.
export function messageKeyOf(entry: FeedEntry): string | undefined {
  return entry.type === 'message' ? `${entry.time}:${entry.from}` : undefined
}

export function timelineItemContainsKey(item: TimelineItem, key: string): boolean {
  if (item.type === 'entry') return messageKeyOf(item.entry) === key
  if (item.type === 'group') return item.messages.some((message) => messageKeyOf(message) === key)
  return false
}
