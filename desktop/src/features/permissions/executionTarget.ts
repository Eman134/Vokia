// Tela em que um modo de execução vale: thread avulsa, card, canal ou o projeto inteiro (nenhum dos três).
export interface ExecutionTarget {
  projectId: number
  itemId?: string
  channelId?: number
  roomId?: string
}

const SUB_ITEM_SEPARATOR = '.'

// Thread sem projeto usa o 0, que nenhum projeto tem.
export function roomExecutionTarget(roomId: string, projectId: number | null): ExecutionTarget {
  return { projectId: projectId ?? 0, roomId }
}

export function executionTargetKey(target: ExecutionTarget): string {
  if (target.roomId !== undefined) return `room:${target.roomId}`
  if (target.itemId !== undefined) return `thread:${target.projectId}:${target.itemId}`
  if (target.channelId !== undefined) return `channel:${target.projectId}:${target.channelId}`
  return `project:${target.projectId}`
}

// Chave i18n do escopo exibido no cabeçalho do menu de modo de execução.
export function executionTargetScopeKey(target: ExecutionTarget | null): string {
  if (!target) return 'permissions.executionMode.scope.project'
  if (target.roomId !== undefined) return 'permissions.executionMode.scope.thread'
  if (target.itemId !== undefined) return 'permissions.executionMode.scope.card'
  if (target.channelId !== undefined) return 'permissions.executionMode.scope.channel'
  return 'permissions.executionMode.scope.project'
}

// Da tela para o que ela herda antes do projeto: etapa → card pai → canal → projeto.
export function executionTargetKeys(target: ExecutionTarget): string[] {
  const keys = [executionTargetKey(target)]
  if (target.roomId !== undefined) return keys
  if (target.itemId?.includes(SUB_ITEM_SEPARATOR)) {
    keys.push(executionTargetKey({ projectId: target.projectId, itemId: target.itemId.split(SUB_ITEM_SEPARATOR)[0] }))
  }
  if (target.itemId !== undefined && target.channelId !== undefined) {
    keys.push(executionTargetKey({ projectId: target.projectId, channelId: target.channelId }))
  }
  return keys
}
