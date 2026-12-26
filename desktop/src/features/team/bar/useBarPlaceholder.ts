import { computed, type Ref } from 'vue'
import type { RailPage } from '../../../shell/railNav'
import { useNavigation } from '../../../shell/useNavigation'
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
import { t } from '../../../i18n'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'

// Destino e texto de apoio da barra: dependem da página, da tela do feed e do fluxo em andamento.
export function useBarPlaceholder(railPage: () => RailPage | null, spans: Ref<readonly MentionSpan[]>) {
  const navigation = useNavigation()
  const feed = useFeed()
  const roster = useRoster()
  const channels = useChannels()
  const threads = useThreads()
  const status = useTeamStatus()
  const flow = useFlow()
  const projects = useProjects()
  const prototype = usePrototypeEditor()
  const rosterOrder = computed(() => roster.agents.map((profile) => profile.id))
  // Com um protótipo aberto, o pedido sem menção vai ao agente dele (ver prototypeBarRoute).
  const prototypeAgent = computed(() => prototype.barTarget?.assignee ?? null)

  const recipient = computed<Agent | null>(
    () =>
      (spans.value[0]?.agent ?? prototypeAgent.value) ??
      screenDestination(navigation.conversationOpen, feed.screen, channels.channels, rosterOrder.value, spans.value[0]?.agent ?? null, threads.screenAssignee).to,
  )

  const placeholder = computed(() =>
    flow.flow !== null
      ? flowPlaceholder(flow.flow)
      : prototypeAgent.value
        ? t('prototype.barPlaceholder', { agent: agentName(prototypeAgent.value) })
        : placeholderFor(
          railPage(),
          projects.selected?.name ?? '',
          status.status,
          status.placeholder,
          screenPlaceholder(navigation.conversationOpen, feed.screen, agentName, channels.channels, rosterOrder.value, undefined, null, threads.screenAssignee),
        ),
  )

  return { placeholder, recipient }
}
