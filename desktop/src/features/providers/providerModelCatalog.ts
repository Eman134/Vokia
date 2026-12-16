// Catálogo do seletor de modelos: fachada dos módulos de catalog/, que reúnem tipos, esforço, cotas, trilho e seções.
export type {
  CollapsedModelItem,
  ProviderCatalogSource,
  ProviderRailItem,
  ProviderRailStatus,
} from './catalog/catalogTypes'
export { EFFORT_LABELS, normalizeReasoningEffort, stripModelEffortSuffix } from './catalog/reasoningEffort'
export { buildProviderRailItems, providerSourceFromStatus } from './catalog/providerRail'
export { buildCollapsedModelSections } from './catalog/modelSections'
export { resolveModelSelectionPayload } from './catalog/modelSelection'
