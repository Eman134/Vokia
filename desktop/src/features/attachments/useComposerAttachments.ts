import { computed, ref, toValue, type MaybeRefOrGetter } from 'vue'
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
import { noProjectNotice } from '../team/projectResolution'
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

interface DraftAttachmentBucket {
  attachments: Attachment[]
  projectId: number | null
  saving: boolean
}

const DEFAULT_DRAFT_KEY = 'default'
const sharedBuckets = ref<Record<string, DraftAttachmentBucket>>({})

function emptyBucket(): DraftAttachmentBucket {
  return { attachments: [], projectId: null, saving: false }
}

export function useComposerAttachments(draftKey?: MaybeRefOrGetter<string>) {
  const feed = useFeed()
  const projects = useProjects()
  // Com draftKey, os anexos ficam num registro compartilhado por thread/canal; sem ele, ficam isolados na instância.
  const buckets = draftKey === undefined ? ref<Record<string, DraftAttachmentBucket>>({}) : sharedBuckets
  const activeKey = computed(() => (draftKey === undefined ? DEFAULT_DRAFT_KEY : toValue(draftKey)))

  function bucketOf(key: string): DraftAttachmentBucket {
    return buckets.value[key] ?? emptyBucket()
  }

  function updateBucket(key: string, next: DraftAttachmentBucket): void {
    if (next.attachments.length === 0 && next.projectId === null && !next.saving) {
      if (buckets.value[key] === undefined) return
      const copy = { ...buckets.value }
      delete copy[key]
      buckets.value = copy
      return
    }
    buckets.value = { ...buckets.value, [key]: next }
  }

  const attachments = computed<Attachment[]>(() => bucketOf(activeKey.value).attachments)
  const projectId = computed<number | null>(() => bucketOf(activeKey.value).projectId)
  const saving = computed<boolean>(() => bucketOf(activeKey.value).saving)

  // Devolve o projeto onde guardar, ou null (com aviso) quando o lote não pode entrar.
  function targetProject(key: string, incoming: number): number | null {
    const selected = projects.selected
    if (selected === null) {
      feed.notify(noProjectNotice())
      return null
    }
    const bucket = bucketOf(key)
    if (bucket.projectId !== null && bucket.projectId !== selected.id) {
      const owner = projects.projects.find((project) => project.id === bucket.projectId)
      feed.notify(
        t('attachments.pendingFromOtherProject', { project: owner?.name ?? bucket.projectId }),
      )
      return null
    }
    if (bucket.attachments.length + incoming > ATTACHMENTS_PER_MESSAGE) {
      feed.notify(t('attachments.maxPerMessage', { max: ATTACHMENTS_PER_MESSAGE }))
      return null
    }
    return selected.id
  }

  function append(key: string, project: number, saved: Attachment[]): void {
    if (saved.length === 0) {
      return
    }
    const current = bucketOf(key)
    updateBucket(key, {
      ...current,
      projectId: project,
      attachments: [...current.attachments, ...saved],
    })
  }

  async function guard(
    incoming: number,
    save: (project: number, key: string, sink: Attachment[]) => Promise<void>,
  ): Promise<Attachment[]> {
    const key = activeKey.value
    if (incoming === 0 || bucketOf(key).saving) {
      return []
    }
    const project = targetProject(key, incoming)
    if (project === null) {
      return []
    }
    updateBucket(key, { ...bucketOf(key), saving: true })
    const saved: Attachment[] = []
    try {
      await save(project, key, saved)
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
    } finally {
      append(key, project, saved)
      updateBucket(key, { ...bucketOf(key), saving: false })
    }
    return saved
  }

  async function addPaths(paths: string[]): Promise<void> {
    await guard(paths.length, async (project, _key, sink) => {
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
    return guard(files.length, async (project, key, sink) => {
      const existingNames = new Set(bucketOf(key).attachments.map((attachment) => attachment.name))
      for (const file of files) {
        const baseName = file.name === '' ? PASTED_IMAGE_NAME : file.name
        const uniqueName = deduplicateFileName(baseName, existingNames)
        existingNames.add(uniqueName)
        const targetFile = uniqueName === file.name ? file : new File([file], uniqueName, { type: file.type })
        sink.push(await saveAttachmentBytes(project, targetFile))
      }
    })
  }

  function detach(id: string, key: string = activeKey.value): void {
    const current = bucketOf(key)
    const remaining = current.attachments.filter((attachment) => attachment.id !== id)
    updateBucket(key, {
      ...current,
      attachments: remaining,
      projectId: remaining.length === 0 ? null : current.projectId,
    })
  }

  async function remove(id: string): Promise<void> {
    const key = activeKey.value
    const owner = bucketOf(key).projectId
    if (owner !== null) {
      try {
        await discardAttachment(owner, id)
      } catch (error) {
        feed.feed.push({ type: 'error', message: String(error) })
        return
      }
    }
    detach(id, key)
  }

  function take(key: string = activeKey.value): AttachmentBatch {
    const current = bucketOf(key)
    const batch = {
      ids: current.attachments.map((attachment) => attachment.id),
      projectId: current.projectId,
      attachments: current.attachments,
    }
    updateBucket(key, {
      ...current,
      attachments: [],
      projectId: null,
    })
    return batch
  }

  function restore(batch: AttachmentBatch, key: string = activeKey.value): void {
    if (batch.attachments.length === 0) {
      return
    }
    const current = bucketOf(key)
    if (current.attachments.length > 0) {
      return
    }
    updateBucket(key, {
      ...current,
      attachments: [...batch.attachments],
      projectId: batch.projectId,
    })
  }

  function replace(
    list: readonly Attachment[],
    ownerProjectId: number | null,
    key: string = activeKey.value,
  ): void {
    const current = bucketOf(key)
    updateBucket(key, {
      ...current,
      attachments: [...list],
      projectId: list.length === 0 ? null : ownerProjectId,
    })
  }

  return { draftKey: activeKey, attachments, projectId, saving, pickFiles, addFiles, detach, remove, take, restore, replace }
}
