import { computed, ref, type Ref } from 'vue'
import type { VokiaPermission } from '../events'
import { answerPermission } from '../teamApi'
import type { FeedEntry } from '../timeline'

// Pedidos de permissão abertos pelos agentes e a resposta do usuário a cada um.
export function usePermissionRequests(feed: Ref<FeedEntry[]>, isSelectedProject: (projectId: number | null | undefined) => boolean) {
  const permissions = ref<VokiaPermission[]>([])
  const projectPermissions = computed(() => permissions.value.filter((permission) => isSelectedProject(permission.projectId)))

  // A thread não tem estado de agente no projeto: a espera dela é o próprio pedido aberto.
  // Fora dos ramos paralelos só um agente fala, e no modelo direto o pedido não traz o id dele.
  function waitsPermission(roomId: string, turn: { targetAgentId: string; isBranch?: boolean }): boolean {
    return permissions.value.some(
      (permission) => permission.roomId === roomId && (!turn.isBranch || permission.agent === turn.targetAgentId),
    )
  }

  function open(permission: VokiaPermission): void {
    permissions.value.push(permission)
  }

  function close(id: string): VokiaPermission | undefined {
    const closed = permissions.value.find((permission) => permission.id === id)
    permissions.value = permissions.value.filter((permission) => permission.id !== id)
    return closed
  }

  async function decide(id: string, allow: boolean, always = false, reason?: string, root = false): Promise<void> {
    try {
      await answerPermission(id, allow, always, reason, root)
    } catch (error) {
      feed.value.push({ type: 'error', message: String(error) })
      close(id)
    }
  }

  return { permissions, projectPermissions, waitsPermission, open, close, decide }
}

export type PermissionRequests = ReturnType<typeof usePermissionRequests>
