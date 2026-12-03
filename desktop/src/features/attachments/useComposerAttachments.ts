import { ref } from 'vue'
import { t } from '../../i18n'
import {
  discardAttachment,
  PASTED_IMAGE_NAME,
  pickAttachmentFiles,
  saveAttachmentBytes,
  saveAttachmentFiles,
  type Attachment,
} from './attachmentsApi'
import { useFeed } from '../team/useFeed'
import { NO_PROJECT_NOTICE } from '../team/projectResolution'
import { useProjects } from '../projects/useProjects'

export const ATTACHMENTS_PER_MESSAGE = 10

export function deduplicateFileName(name: string, existingNames: Iterable<string>): string {
  const taken = new Set(existingNames)
  if (!taken.has(name)) {
    return name
  }
  const lastDot = name.lastIndexOf('.')
  const hasExtension = lastDot > 0 && lastDot < name.length - 1
  const stem = hasExtension ? name.slice(0, lastDot) : name
  const ext = hasExtension ? name.slice(lastDot) : ''
  let suffix = 2
  while (taken.has(`${stem}-${suffix}${ext}`)) {
    suffix += 1
  }
  return `${stem}-${suffix}${ext}`
}

export function insertAttachmentMarkers(
  text: string,
  start: number,
  end: number,
  saved: readonly Pick<Attachment, 'name'>[],
): { text: string; caret: number } {
  const marker = saved.map((attachment) => `[${attachment.name}]`).join(' ')
  const safeStart = Math.max(0, Math.min(start, text.length))
  const safeEnd = Math.max(safeStart, Math.min(end, text.length))
  return {
    text: `${text.slice(0, safeStart)}${marker}${text.slice(safeEnd)}`,
    caret: safeStart + marker.length,
  }
}

export function removeAttachmentMarker(text: string, name: string): string {
  const marker = `[${name}]`
  if (!text.includes(marker)) {
    return text
  }
  return text.split(marker).join('').replace(/ {2,}/g, ' ').trim()
}

export function unplacedAttachments(
  text: string,
  attachments: readonly Attachment[],
): Attachment[] {
  return attachments.filter((attachment) => !text.includes(`[${attachment.name}]`))
}

export interface AttachmentBatch {
  ids: string[]
  projectId: number | null
  attachments: Attachment[]
}

export function useComposerAttachments() {
  const feed = useFeed()
  const projects = useProjects()
  const attachments = ref<Attachment[]>([])
  const projectId = ref<number | null>(null)
  const saving = ref(false)

  // Devolve o projeto onde guardar, ou null (com aviso) quando o lote não pode entrar.
  function targetProject(incoming: number): number | null {
    const selected = projects.selected
    if (selected === null) {
      feed.notify(NO_PROJECT_NOTICE)
      return null
    }
    if (projectId.value !== null && projectId.value !== selected.id) {
      const owner = projects.projects.find((project) => project.id === projectId.value)
      feed.notify(
        t('attachments.pendingFromOtherProject', { project: owner?.name ?? projectId.value }),
      )
      return null
    }
    if (attachments.value.length + incoming > ATTACHMENTS_PER_MESSAGE) {
      feed.notify(t('attachments.maxPerMessage', { max: ATTACHMENTS_PER_MESSAGE }))
      return null
    }
    return selected.id
  }

  function append(project: number, saved: Attachment[]): void {
    if (saved.length === 0) {
      return
    }
    projectId.value = project
    attachments.value = [...attachments.value, ...saved]
  }

  async function guard(incoming: number, save: (project: number, sink: Attachment[]) => Promise<void>): Promise<Attachment[]> {
    if (incoming === 0 || saving.value) {
      return []
    }
    const project = targetProject(incoming)
    if (project === null) {
      return []
    }
    saving.value = true
    const saved: Attachment[] = []
    try {
      await save(project, saved)
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
    } finally {
      append(project, saved)
      saving.value = false
    }
    return saved
  }

  async function addPaths(paths: string[]): Promise<void> {
    await guard(paths.length, async (project, sink) => {
      sink.push(...(await saveAttachmentFiles(project, paths)))
    })
  }

  async function pickFiles(): Promise<void> {
    try {
      await addPaths(await pickAttachmentFiles())
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
    }
  }

  async function addFiles(files: File[]): Promise<Attachment[]> {
    return guard(files.length, async (project, sink) => {
      const existingNames = new Set(attachments.value.map((attachment) => attachment.name))
      for (const file of files) {
        const baseName = file.name === '' ? PASTED_IMAGE_NAME : file.name
        const uniqueName = deduplicateFileName(baseName, existingNames)
        existingNames.add(uniqueName)
        const targetFile = uniqueName === file.name ? file : new File([file], uniqueName, { type: file.type })
        sink.push(await saveAttachmentBytes(project, targetFile))
      }
    })
  }

  async function remove(id: string): Promise<void> {
    const owner = projectId.value
    if (owner === null) {
      return
    }
    try {
      await discardAttachment(owner, id)
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      return
    }
    attachments.value = attachments.value.filter((attachment) => attachment.id !== id)
    if (attachments.value.length === 0) {
      projectId.value = null
    }
  }

  function take(): AttachmentBatch {
    const batch = {
      ids: attachments.value.map((attachment) => attachment.id),
      projectId: projectId.value,
      attachments: attachments.value,
    }
    attachments.value = []
    projectId.value = null
    return batch
  }

  function restore(batch: AttachmentBatch): void {
    attachments.value = batch.attachments
    projectId.value = batch.projectId
  }

  return { attachments, projectId, saving, pickFiles, addFiles, addPaths, remove, take, restore }
}
