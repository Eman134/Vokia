import type { PlanStageView } from './planDocument'
import type { PlanTab } from './PlanTabBar.vue'

export const OVERVIEW_TAB = 'overview'
const STAGE_TAB_PREFIX = 'stage-'

export function stageTabId(index: number): string {
  return `${STAGE_TAB_PREFIX}${index}`
}

export function activeStageIndex(tabId: string): number {
  return tabId.startsWith(STAGE_TAB_PREFIX) ? Number(tabId.slice(STAGE_TAB_PREFIX.length)) : -1
}

export function planTabs(stages: readonly Pick<PlanStageView, 'n' | 'title'>[], overviewLabel: string): PlanTab[] {
  return [
    { id: OVERVIEW_TAB, label: overviewLabel },
    ...stages.map((stage, index) => ({ id: stageTabId(index), label: stage.title || `#${stage.n}`, mark: `${index + 1}.` })),
  ]
}
