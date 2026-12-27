import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useNavigation } from '../../shell/useNavigation'
import { usePageFocused } from '../../ui/pageVisibility'
import { useProjects } from '../projects/useProjects'
import { useSidePanel } from '../sidePanel/useSidePanel'
import { onEvent } from '../team/eventRegistry'
import { useFeed } from '../team/useFeed'
import { usePtyTerminals } from '../terminal/usePtyTerminals'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from './channelRouting'
import { useChannels } from './useChannels'
import { listUnread, markConversationRead, type ConversationRef, type UnreadConversation } from './unreadApi'

const LEGACY_STORAGE_PREFIX = 'vokia.unread.'
const RELOAD_DELAY_MS = 300

// O id de uma conversa sem card já é único: o projeto dela pode mudar sem perder a leitura.
function keyOf({ projectId, kind, reference }: ConversationRef): string {
  return kind === 'room' ? `${kind}:${reference}` : `${projectId}:${kind}:${reference}`
}

function dropLegacyRecords(): void {
  try {
    Object.keys(localStorage)
      .filter((key) => key.startsWith(LEGACY_STORAGE_PREFIX))
      .forEach((key) => localStorage.removeItem(key))
  } catch {
    // Armazenamento indisponível: não há registro antigo a limpar.
  }
}

// Não lidas de todos os projetos, contadas e gravadas pelo banco.
export const useUnread = defineStore('unread', () => {
  const navigation = useNavigation()
  const projects = useProjects()
  const feed = useFeed()
  const ephemeral = useEphemeral()
  const channels = useChannels()
  const terminals = usePtyTerminals()
  const sidePanel = useSidePanel()
  const workspaceTree = useWorkspaceTree()
  const focused = usePageFocused()
  const unread = ref(new Map<string, UnreadConversation>())
  let timer: ReturnType<typeof setTimeout> | undefined

  async function load(): Promise<void> {
    try {
      const rows = await listUnread()
      unread.value = new Map(rows.map((row) => [keyOf(row), row]))
    } catch (error) {
      console.warn('[unread] falha ao carregar não lidas:', error)
    }
  }

  function scheduleLoad(): void {
    clearTimeout(timer)
    timer = setTimeout(() => void load(), RELOAD_DELAY_MS)
  }

  // Terminais, editor em tela cheia ou outro programa na frente: a conversa segue aberta, mas o usuário não a vê.
  const covered = computed(() => terminals.workspaceOpen || (sidePanel.tabsShown && workspaceTree.editorLayout === 'full'))

  const openConversation = computed<ConversationRef | null>(() => {
    if (!focused.value || covered.value || navigation.page !== 'work-hub') return null
    if (navigation.workView.kind === 'room') return { projectId: null, kind: 'room', reference: navigation.workView.roomId }
    const projectId = projects.selected?.id ?? null
    if (!navigation.conversationOpen || projectId === null) return null
    const screen = feed.screen
    if (screen.kind === 'thread') return { projectId, kind: 'thread', reference: screen.itemId }
    if (screen.kind !== 'channel') return null
    const channelId = screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel
    return { projectId, kind: 'channel', reference: String(channelId) }
  })
  const openKey = computed(() => (openConversation.value ? keyOf(openConversation.value) : null))

  function isUnread(conversation: ConversationRef): boolean {
    const key = keyOf(conversation)
    return key !== openKey.value && unread.value.has(key)
  }

  function hasUnreadChannel(projectId: number): boolean {
    return [...unread.value].some(([key, row]) => row.kind === 'channel' && row.projectId === projectId && key !== openKey.value)
  }

  // A conversa à vista nunca fica não lida: marca ao abrir, ao voltar a ela e a cada novidade.
  watch(
    () => (openKey.value === null ? undefined : unread.value.get(openKey.value)),
    async (arrived) => {
      if (!arrived) return
      try {
        await markConversationRead(arrived)
        unread.value.delete(keyOf(arrived))
      } catch (error) {
        console.warn('[unread] falha ao marcar como lida:', error)
      }
    },
  )
  watch(() => Math.max(0, ...ephemeral.rooms.map((room) => room.lastActivityAt)), scheduleLoad)
  // Concluir e reabrir mudam o que conta sem chegar mensagem nova.
  watch(() => ephemeral.rooms.filter((room) => room.isConcluded).map((room) => room.id).join(), scheduleLoad)

  // Excluir ou arquivar canal, ou excluir projeto, muda o que conta sem chegar mensagem nova.
  watch(() => [...channels.channels.map((channel) => channel.id), '|', ...projects.projects.map((project) => project.id)].join(), scheduleLoad)

  const unregister = [onEvent('message', scheduleLoad), onEvent('task-result', scheduleLoad), onEvent('backlog-changed', scheduleLoad)]
  onScopeDispose(() => {
    clearTimeout(timer)
    unregister.forEach((off) => off())
  })
  dropLegacyRecords()
  void load()

  return { isUnread, hasUnreadChannel }
})
