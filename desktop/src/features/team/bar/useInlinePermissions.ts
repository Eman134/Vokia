import { computed } from 'vue'
import { useNavigation } from '../../../shell/useNavigation'
import { permissionMatchesScreen } from '../conversation/useScreenInbox'
import { useFeed } from '../useFeed'

// Na barra embutida de uma conversa entra só a permissão daquela tela; as de fora aparecem no status global.
export function useInlinePermissions(docked: () => boolean) {
  const feed = useFeed()
  const navigation = useNavigation()

  return computed(() => {
    if (!docked()) return feed.projectPermissions
    if (!navigation.conversationOpen) return []
    return feed.projectPermissions.filter((permission) => permissionMatchesScreen(permission, feed.screen, false))
  })
}
