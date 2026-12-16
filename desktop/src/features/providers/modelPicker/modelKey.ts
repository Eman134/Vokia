import type { CollapsedModelItem } from '../providerModelCatalog'

export function modelKey(item: Pick<CollapsedModelItem, 'providerId' | 'baseModelId'>): string {
  return `${item.providerId}::${item.baseModelId}`
}
