export function formatMessageRef(entry: { time: number; id?: number }): string {
  return entry.id !== undefined ? `msg-${entry.time}-${entry.id}` : `msg-${entry.time}`
}
