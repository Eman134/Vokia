import { registerAgentActivityEvents } from '../teammap/useAgentActivity'
import { registerArtifactEvents } from '../artifacts/useArtifacts'
import { registerPrototypeEvents } from '../prototype/prototypeEvents'
import { registerBacklogEvents } from '../backlog/useBacklog'
import { registerConsoleEvents } from '../console/useConsole'
import { registerDecisionEvents } from '../decisions/useDecisions'
import { registerProjectEvents } from '../projects/useProjects'
import { registerStepRouteEvents } from '../routing/useStepRoutes'
import { registerExecutionModeEvents } from '../permissions/useExecutionMode'
import { registerLearningSuggestionEvents } from '../memory/useLearningSuggestions'
import { registerOrchestrationEvents } from '../orchestration/useOrchestration'
import { registerAgentControlEvents } from '../panel/useAgentControl'
import { registerActiveLlmEvents } from '../providers/useActiveLlm'
import { registerProviderEvents } from '../providers/useProviders'
import { registerAgentRunningOnEvents } from '../providers/useAgentRunningOn'
import { registerTemporaryOverrideEvents } from '../providers/useTemporaryOverrides'
import { registerEconomyEvents } from '../usage/useEconomy'
import { registerUsageEvents } from '../usage/useUsage'
import { registerUsageLimitEvents } from '../usage/useUsageLimit'
import { registerRosterEvents } from './useRoster'
import { registerTaskCardEvents } from './taskCard/useTaskCards'
import { registerTurnPlanEvents } from './useTurnPlans'

// Um store novo que trate eventos do backend exporta o seu registrar e entra aqui; useFeed.ts não muda.
export function registerEventHandlers(): void {
  registerAgentActivityEvents()
  registerAgentControlEvents()
  registerActiveLlmEvents()
  registerArtifactEvents()
  registerPrototypeEvents()
  registerBacklogEvents()
  registerConsoleEvents()
  registerDecisionEvents()
  registerProjectEvents()
  registerEconomyEvents()
  registerExecutionModeEvents()
  registerLearningSuggestionEvents()
  registerOrchestrationEvents()
  registerProviderEvents()
  registerRosterEvents()
  registerStepRouteEvents()
  registerTaskCardEvents()
  registerTemporaryOverrideEvents()
  registerAgentRunningOnEvents()
  registerTurnPlanEvents()
  registerUsageEvents()
  registerUsageLimitEvents()
}
