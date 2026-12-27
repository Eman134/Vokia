import { onScopeDispose, readonly, ref, watch, type Ref } from 'vue'
import type { ToolActivity } from '../events'
import type { ActivityRowModel } from './activityRowModel'

export const TOOL_GROUPING_DELAY_MS = 1200

const COMPACT_THRESHOLD = 3
const MAX_TRAILING_RUNNING = 2

// As últimas ferramentas em execução ficam sempre fora do resumo recolhido.
function compactableCount(tools: readonly ToolActivity[]): number {
  let trailing = 0
  while (trailing < MAX_TRAILING_RUNNING && tools[tools.length - 1 - trailing]?.status === 'running') trailing += 1
  return tools.length - trailing
}

/**
 * Quantas ferramentas do início da lista já podem ir para o resumo recolhido.
 * Cada uma espera o delay depois de concluir; as que já existiam ao montar (ou ao trocar de turno) entram direto.
 */
export function useToolGroupingDelay(
  tools: () => readonly ToolActivity[],
  rowsOf: (tools: readonly ToolActivity[]) => readonly ActivityRowModel[],
): Readonly<Ref<number>> {
  const groupedCount = ref(0)
  const groupedIds = new Set<string>()
  const compactableSince = new Map<string, number>()
  let knownIds: Set<string> | undefined
  let timer: ReturnType<typeof setTimeout> | undefined

  function clearTimer(): void {
    clearTimeout(timer)
    timer = undefined
  }

  // Só corta no início de uma linha: dividir um "Leu 3x" trocaria a linha visível e voltaria a piscar.
  function rowBoundary(list: readonly ToolActivity[], current: number, ready: number): number {
    if (ready === list.length) return ready
    const rowIds = new Set(rowsOf(list.slice(current)).map((row) => row.id))
    for (let index = ready; index > current; index -= 1) {
      if (rowIds.has(list[index].callId)) return index
    }
    return current
  }

  function nextCount(list: readonly ToolActivity[], current: number, ready: number, isHistory: boolean): number {
    if (ready <= current || ready < COMPACT_THRESHOLD) return current
    if (current === 0 && rowsOf(list).length < COMPACT_THRESHOLD) return 0
    if (isHistory) return ready
    const boundary = rowBoundary(list, current, ready)
    return boundary < COMPACT_THRESHOLD ? current : boundary
  }

  function update(): void {
    clearTimer()
    const list = tools()
    const now = Date.now()
    const known = knownIds
    const isHistory = known === undefined || (known.size > 0 && !list.some((tool) => known.has(tool.callId)))
    if (isHistory) {
      groupedIds.clear()
      compactableSince.clear()
    }
    knownIds = new Set(list.map((tool) => tool.callId))

    const compactable = compactableCount(list)
    // Ao vivo o relógio só começa quando a ferramenta conclui, mesmo que outra depois dela termine antes.
    for (const tool of list.slice(0, compactable)) {
      if (compactableSince.has(tool.callId)) continue
      if (isHistory) compactableSince.set(tool.callId, now - TOOL_GROUPING_DELAY_MS)
      else if (tool.status !== 'running') compactableSince.set(tool.callId, now)
    }
    const remainingOf = (tool: ToolActivity): number =>
      (compactableSince.get(tool.callId) ?? Infinity) + TOOL_GROUPING_DELAY_MS - now
    const firstHeld = list.slice(0, compactable).findIndex((tool) => remainingOf(tool) > 0)
    const ready = firstHeld === -1 ? compactable : firstHeld

    // Pelo id, não pela posição: o começo da lista pode ser descartado quando ela atinge o limite.
    const current = list.reduce((count, tool, index) => (groupedIds.has(tool.callId) ? index + 1 : count), 0)
    const next = nextCount(list, current, ready, isHistory)
    for (const tool of list.slice(0, next)) groupedIds.add(tool.callId)
    groupedCount.value = next

    // Ferramenta ainda em execução não agenda nada: a mudança de status dispara o watch.
    const wait = firstHeld === -1 ? Infinity : remainingOf(list[firstHeld])
    if (Number.isFinite(wait)) timer = setTimeout(update, wait)
  }

  watch(() => tools().map((tool) => `${tool.callId}:${tool.status}`).join('|'), update, { immediate: true })
  onScopeDispose(clearTimer)

  return readonly(groupedCount)
}
