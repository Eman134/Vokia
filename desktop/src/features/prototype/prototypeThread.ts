import { t } from '../../i18n'
import { createBacklogItem, moveBacklogItem, saveBacklogItem } from '../backlog/backlogApi'
import { useArtifacts } from '../artifacts/useArtifacts'
import { formatAttachmentsBlock } from '../attachments/attachmentBlock'
import type { AttachmentBatch } from '../attachments/useComposerAttachments'
import { useBacklog } from '../backlog/useBacklog'
import { GENERAL_CHANNEL_ID } from '../channels/channelRouting'
import type { Agent } from '../team/events'
import { useRequests } from '../team/useRequests'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import { useWorkHub } from '../workHub/useWorkHub'

export interface PrototypeThreadTarget {
  projectId: number
  documentId: string
  title: string
  agent: Agent
  itemId?: string | null
  originRoomId?: string | null
}

export type PrototypeRouteDestination =
  | { kind: 'room'; roomId: string }
  | { kind: 'card'; itemId: string }
  | { kind: 'none' }

function artifactUrl(documentId: string): string {
  return `artifact://${documentId}`
}

function openOriginRoomId(originRoomId: string | null | undefined): string | null {
  if (!originRoomId) return null
  const room = useEphemeral().rooms.find((candidate) => candidate.id === originRoomId)
  if (!room || room.isConcluded) return null
  return room.id
}

function openOriginCardId(originItemId: string | null | undefined): string | null {
  if (!originItemId) return null
  const item = useBacklog().items.find((candidate) => candidate.id === originItemId)
  if (!item || item.column === 'Done') return null
  return item.id
}

function findExistingThread(documentId: string, originItemId?: string | null): string | null {
  const direct = openOriginCardId(originItemId)
  if (direct !== null) return direct
  const backlog = useBacklog()
  const url = artifactUrl(documentId)
  const existing = backlog.items.find(
    (item) =>
      item.column !== 'Done' &&
      (item.description?.includes(url) || item.links?.some((link) => link.url === url)),
  )
  return existing?.id ?? null
}

// Garante uma thread dedicada para o protótipo no projeto e agente responsáveis; reutiliza uma aberta se já existir.
export async function ensurePrototypeThread(target: PrototypeThreadTarget): Promise<string | null> {
  const existing = findExistingThread(target.documentId, target.itemId)
  if (existing !== null) return existing

  const url = artifactUrl(target.documentId)
  const baseTitle = target.title.trim() || t('prototype.request.untitled')
  const description = `[${baseTitle}](${url})`
  const links = [{ id: `proto-${target.documentId}`, label: baseTitle, url }]

  let created
  try {
    created = await createBacklogItem(target.projectId, {
      title: baseTitle,
      description,
      origin: 'conversa',
      links,
    })
  } catch {
    try {
      const suffix = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
      created = await createBacklogItem(target.projectId, {
        title: `${baseTitle} (${suffix})`,
        description,
        origin: 'conversa',
        links,
      })
    } catch {
      return null
    }
  }

  try {
    await saveBacklogItem(target.projectId, created, { ...created, who: target.agent })
    await moveBacklogItem(target.projectId, created.id, 'In progress')
  } catch {
    // Mesmo se a atribuição falhar, a thread já existe e o envio vai para o agente responsável.
  }

  const backlog = useBacklog()
  void backlog.reloadAfterAgentChange(target.projectId)
  void useWorkHub().reloadThreads()
  return created.id
}

function summaryOriginFor(documentId: string): { itemId?: string | null; originRoomId?: string | null } {
  const summary = useArtifacts().documents.find((document) => document.id === documentId)
  if (!summary) return {}
  return {
    itemId: summary.itemId ?? null,
    originRoomId: summary.originRoomId ?? null,
  }
}

// Ordem de roteamento: sala de origem aberta → card de origem aberto → card aberto citado ou novo card.
export async function resolvePrototypeRouteTarget(target: PrototypeThreadTarget): Promise<PrototypeRouteDestination> {
  const summaryOrigin = summaryOriginFor(target.documentId)
  const originRoomId = target.originRoomId ?? summaryOrigin.originRoomId
  const itemId = target.itemId ?? summaryOrigin.itemId
  const roomId = openOriginRoomId(originRoomId)
  if (roomId !== null) return { kind: 'room', roomId }
  const cardId = openOriginCardId(itemId)
  if (cardId !== null) return { kind: 'card', itemId: cardId }
  const ensured = await ensurePrototypeThread({ ...target, itemId, originRoomId })
  return ensured !== null ? { kind: 'card', itemId: ensured } : { kind: 'none' }
}

export async function sendPrototypeRequest(
  target: PrototypeThreadTarget,
  body: string,
  attachments?: AttachmentBatch,
): Promise<{ sent: boolean; destination: PrototypeRouteDestination }> {
  const destination = await resolvePrototypeRouteTarget(target)
  const hasAttachments = Boolean(attachments && attachments.attachments.length > 0)
  if (destination.kind === 'room') {
    const ephemeral = useEphemeral()
    const room = ephemeral.rooms.find((candidate) => candidate.id === destination.roomId)
    const attachBlock = hasAttachments
      ? formatAttachmentsBlock(attachments!.attachments, {
          directProvider: room ? room.members.length === 0 : false,
        })
      : ''
    const roomBody = attachBlock ? `${body}${body ? '\n\n' : ''}${attachBlock}` : body
    const sent = await ephemeral.sendDirectNow(destination.roomId, roomBody)
    return { sent, destination }
  }
  const sent = await useRequests().send(body, target.agent, {
    projectId: target.projectId,
    itemId: destination.kind === 'card' ? destination.itemId : undefined,
    channelId: destination.kind === 'none' ? GENERAL_CHANNEL_ID : undefined,
    attachments: hasAttachments ? attachments!.ids : undefined,
    attachmentItems: hasAttachments ? attachments!.attachments : undefined,
    attachmentsProjectId: hasAttachments ? attachments!.projectId : undefined,
    userAuthored: true,
  })
  return { sent, destination }
}
