import { computed, type Ref } from 'vue'
import type { RailPage } from '../../../shell/railNav'
import { useChannels } from '../../channels/useChannels'
import { useProjects } from '../../projects/useProjects'
import { agentName } from '../agents'
import type { MentionSpan } from '../composerMentions'
import { placeholderFor } from '../composerPlaceholder'
import type { Agent } from '../events'
import { flowPlaceholder } from '../flowSteps'
import { screenDestination, screenPlaceholder } from '../screenRecipient'
import { useFeed } from '../useFeed'
import { useFlow } from '../useFlow'
import { useRoster } from '../useRoster'
import { useTeamStatus } from '../useTeamStatus'
import { useThreads } from '../useThreads'

// Destino e texto de apoio da barra: dependem da página, da tela do feed e do fluxo em andamento.
export function useBarPlaceholder(railPage: () => RailPage | null, spans: Ref<readonly MentionSpan[]>) {
  const feed = useFeed()
  const roster = useRoster()
  const channels = useChannels()
  const threads = useThreads()
  const status = useTeamStatus()
  const flow = useFlow()
  const projects = useProjects()
  const rosterOrder = computed(() => roster.agents.map((profile) => profile.id))

  const recipient = computed<Agent | null>(
    () =>
      screenDestination(railPage(), feed.screen, channels.channels, rosterOrder.value, spans.value[0]?.agent ?? null, threads.screenAssignee).to,
  )

  const placeholder = computed(() =>
    flow.flow !== null
      ? flowPlaceholder(flow.flow)
      : placeholderFor(
          railPage(),
          projects.selected?.name ?? '',
          status.status,
          status.placeholder,
          screenPlaceholder(railPage(), feed.screen, agentName, channels.channels, rosterOrder.value, undefined, null, threads.screenAssignee),
        ),
  )

  return { placeholder, recipient }
}
