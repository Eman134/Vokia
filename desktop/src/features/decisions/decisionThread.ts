const PLAN_ITEM_PREFIX = 'plano-'

// A decisão de um item do plano (plano-<card>.<n>) pertence à thread do card.
export function belongsToThread(itemId: string, rootId: string): boolean {
  return itemId === rootId || itemId.startsWith(`${PLAN_ITEM_PREFIX}${rootId}.`)
}
