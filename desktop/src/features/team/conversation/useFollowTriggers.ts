import { watch } from 'vue'
import { useConsole } from '../../console/useConsole'
import { useFeed } from '../useFeed'
import { useTurnPlans } from '../useTurnPlans'
import type { ActiveThread } from './useActiveThread'
import type { ConversationScroll } from './useConversationScroll'
import type { PendingActivity } from './usePendingActivity'
import type { ScreenInbox } from './useScreenInbox'

// Tudo o que cresce no fim do fio (mensagem, permissão, ferramenta, pensamento, plano) mantém a rolagem colada nele.
export function useFollowTriggers(scroll: ConversationScroll, inbox: ScreenInbox, pending: PendingActivity, active: ActiveThread): void {
  const feed = useFeed()
  const consoleStore = useConsole()
  const turnPlans = useTurnPlans()

  const thinkingSeq = () =>
    pending.agents.value.reduce(
      (total, agent) => total + (feed.stateOf(agent.id) === 'thinking' ? (consoleStore.entriesOf(agent.id).at(-1)?.seq ?? 0) : 0),
      0,
    )
  const planStamps = () => pending.agents.value.map((agent) => turnPlans.livePlanOf(agent.id, active.itemId.value)?.updatedAt ?? 0).join(',')

  watch(
    [
      () => feed.feed.length,
      () => feed.timeline.length,
      () => inbox.permissions.value.length,
      () => pending.agents.value.map((agent) => agent.id).join(','),
      () => pending.runs.value.reduce((total, run) => total + (run.activity?.tools.length ?? 0), 0),
      () => feed.screen,
      thinkingSeq,
      planStamps,
    ],
    scroll.followEnd,
  )
}
