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

// Da tela para o que ela herda antes do projeto: a etapa segue o card de que faz parte.
export function executionTargetKeys(target: ExecutionTarget): string[] {
  const keys = [executionTargetKey(target)]
  if (target.itemId?.includes(SUB_ITEM_SEPARATOR)) {
    keys.push(executionTargetKey({ projectId: target.projectId, itemId: target.itemId.split(SUB_ITEM_SEPARATOR)[0] }))
  }
  return keys
}
