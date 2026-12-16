import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ContextGraphNodeKind } from '../learningApi'

const KIND_KEY: Record<ContextGraphNodeKind, string> = {
  decision: 'memory.graphPanel.kindDecision',
  keyword: 'memory.graphPanel.kindKeyword',
  memory: 'memory.graphPanel.kindMemory',
  card: 'memory.graphPanel.kindCard',
  file: 'memory.graphPanel.kindFile',
  artifact: 'memory.graphPanel.kindArtifact',
  cluster: 'memory.graphPanel.kindCluster',
}

export function useKindLabels() {
  const { t } = useI18n()
  return computed(() => Object.fromEntries(Object.entries(KIND_KEY).map(([kind, key]) => [kind, t(key)])) as Record<ContextGraphNodeKind, string>)
}
