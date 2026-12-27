import { computed, ref } from 'vue'
import { useNavigation } from '../../../shell/useNavigation'
import { permissionMatchesScreen } from '../conversation/useScreenInbox'
import { useFeed } from '../useFeed'

// Ocultar tira o pedido só da barra: ele continua esperando em Decisões e na conversa.
const hiddenIds = ref<ReadonlySet<string>>(new Set())

// Na barra embutida de uma conversa entra só a permissão daquela tela; as de fora aparecem no status global.
export function useInlinePermissions(docked: () => boolean) {
  const feed = useFeed()
  const navigation = useNavigation()

  const permissions = computed(() => {
    const waiting = feed.projectPermissions.filter((permission) => !hiddenIds.value.has(permission.id))
    if (!docked()) return waiting
    if (!navigation.conversationOpen) return []
    return waiting.filter((permission) => permissionMatchesScreen(permission, feed.screen, false))
  })

  function hide(): void {
    const stillWaiting = feed.projectPermissions.filter((permission) => hiddenIds.value.has(permission.id))
    hiddenIds.value = new Set([...stillWaiting, ...permissions.value].map((permission) => permission.id))
  }

  return { permissions, hide }
}
