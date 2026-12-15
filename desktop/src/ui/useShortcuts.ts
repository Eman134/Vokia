import { onMounted, onUnmounted } from 'vue'

export interface ShortcutMap {
  [key: string]: (event: KeyboardEvent) => void
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  const tag = target.tagName
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true
  if (target.isContentEditable) return true
  return target.closest('[contenteditable="true"]') !== null
}

export function useShortcuts(
  handlers: ShortcutMap,
  options: { enabled?: () => boolean } = {},
): void {
  function onKeydown(event: KeyboardEvent): void {
    if (options.enabled && !options.enabled()) return
    if (event.ctrlKey || event.metaKey || event.altKey) return
    if (isEditableTarget(event.target)) return
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key
    const handler = handlers[key] ?? handlers[event.key]
    if (!handler) return
    event.preventDefault()
    handler(event)
  }

  onMounted(() => window.addEventListener('keydown', onKeydown))
  onUnmounted(() => window.removeEventListener('keydown', onKeydown))
}
