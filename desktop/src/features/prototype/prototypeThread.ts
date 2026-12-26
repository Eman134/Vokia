import { t } from '../../i18n'
import { createBacklogItem, moveBacklogItem, saveBacklogItem } from '../backlog/backlogApi'
import { useBacklog } from '../backlog/useBacklog'
import type { Agent } from '../team/events'
import { useWorkHub } from '../workHub/useWorkHub'

export interface PrototypeThreadTarget {
  projectId: number
  documentId: string
  title: string
  agent: Agent
}

function artifactUrl(documentId: string): string {
  return `artifact://${documentId}`
}

function findExistingThread(documentId: string): string | null {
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
  const existing = findExistingThread(target.documentId)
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
