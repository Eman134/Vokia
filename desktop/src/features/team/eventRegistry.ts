import type { VokiaEvent } from './events'

type EventType = VokiaEvent['type']
type EventOf<T extends EventType> = Extract<VokiaEvent, { type: T }>
type AnyHandler = (event: VokiaEvent) => void

const handlers = new Map<EventType, AnyHandler[]>()
let openGroup: (() => void)[] | null = null

// Cada store registra os tipos que trata; quem escuta o backend só chama dispatchVokiaEvent. Devolve o cancelamento do registro.
export function onEvent<T extends EventType>(type: T, handler: (event: EventOf<T>) => void): () => void {
  const entry = handler as AnyHandler
  handlers.set(type, [...(handlers.get(type) ?? []), entry])
  const cancel = (): void => {
    handlers.set(type, (handlers.get(type) ?? []).filter((registered) => registered !== entry))
  }
  openGroup?.push(cancel)
  return cancel
}

// Junta os registros feitos dentro de `register` num cancelamento só: quem reabre a conexão não pode somar tratadores.
export function onEventGroup(register: () => void): () => void {
  const group: (() => void)[] = []
  openGroup = group
  try {
    register()
  } finally {
    openGroup = null
  }
  return () => group.forEach((cancel) => cancel())
}

export function dispatchVokiaEvent(event: VokiaEvent): void {
  const registered = handlers.get(event.type) ?? []
  if (registered.length === 0 && import.meta.env.DEV) {
    console.warn(`Evento sem handler: "${event.type}"`)
  }
  for (const handler of registered) handler(event)
}
