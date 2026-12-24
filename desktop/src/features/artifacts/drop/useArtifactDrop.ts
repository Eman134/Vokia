import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { formatSize } from '../../attachments/attachmentBlock'
import { createArtifact, importArtifactFile, importArtifactLink, LINK_KIND, type ArtifactDocument } from '../artifactApi'
import { isReadableFile } from '../preview/artifactMedia'
import { hasTriageContent, useArtifactTriage } from '../useArtifactTriage'
import { useArtifacts } from '../useArtifacts'
import { isPlainFileDrag, readDroppedItems, type DroppedItem } from './droppedContent'
import { useExternalDrag } from './useExternalDrag'

// Igual a ARTIFACT_IMPORT_MAX_BYTES do Rust: recusar antes de ler evita carregar o arquivo na memória à toa.
const ARTIFACT_IMPORT_MAX_BYTES = 100 * 1024 * 1024

// `links`: com um artefato aberto, arquivo continua indo para a barra e só link ou texto vira artefato.
export type DropMode = 'off' | 'all' | 'links'

interface ArtifactDropInput {
  mode: () => DropMode
  onImported: (documents: ArtifactDocument[]) => void
}

export function useArtifactDrop({ mode, onImported }: ArtifactDropInput) {
  const { t } = useI18n()
  const artifacts = useArtifacts()
  const triage = useArtifactTriage()
  const items = ref<DroppedItem[]>([])
  const withTriage = ref(false)
  const instructions = ref('')
  const importing = ref(false)
  const error = ref<string | null>(null)
  const reviewing = computed(() => items.value.length > 0)
  const triageable = computed(() => items.value.some((item) => item.source !== 'file' || isReadableFile(item.name)))
  const knownUrls = computed(() => new Set(artifacts.documents.filter((summary) => summary.kind === LINK_KIND && !summary.archivedAt).map((summary) => summary.sourceUrl)))

  const { dragging } = useExternalDrag({
    accepts: (event) => !reviewing.value && (mode() === 'all' || (mode() === 'links' && !isPlainFileDrag(event))),
    onDrop: (transfer) => void receive(transfer),
  })

  async function receive(transfer: DataTransfer): Promise<void> {
    const dropped = await readDroppedItems(transfer)
    error.value = null
    instructions.value = ''
    withTriage.value = dropped.some((item) => item.source === 'link')
    items.value = dropped
  }

  function cancel(): void {
    if (!importing.value) items.value = []
  }

  function isKnown(item: DroppedItem): boolean {
    return item.source === 'link' && knownUrls.value.has(item.name)
  }

  async function importItem(projectId: number, item: DroppedItem): Promise<ArtifactDocument> {
    if (item.source === 'link') return importArtifactLink(projectId, item.name)
    if (item.source === 'text') return createArtifact(projectId, { kind: 'documento', title: item.name, body: item.text })
    if (item.file.size > ARTIFACT_IMPORT_MAX_BYTES) {
      throw new Error(
        t('artifacts.drop.tooLarge', {
          name: item.name,
          size: formatSize(item.file.size),
          limit: formatSize(ARTIFACT_IMPORT_MAX_BYTES),
        }),
      )
    }
    return importArtifactFile(projectId, item.file)
  }

  // Ler uma pasta como arquivo falha no navegador com um DOMException genérico.
  function reasonOf(cause: unknown, item: DroppedItem): string {
    if (cause instanceof DOMException) return t('artifacts.drop.unreadable', { name: item.name })
    return cause instanceof Error ? cause.message : String(cause)
  }

  // Quem falha continua na lista com o motivo; o que já virou artefato sai dela e não é criado de novo.
  async function confirm(): Promise<void> {
    const projectId = artifacts.loadedProjectId
    if (projectId === null || importing.value) return
    importing.value = true
    error.value = null
    const created: ArtifactDocument[] = []
    const failed: DroppedItem[] = []
    for (const item of items.value) {
      try {
        created.push(await artifacts.commit(projectId, (id) => importItem(id, item)))
      } catch (cause) {
        failed.push(item)
        error.value ??= reasonOf(cause, item)
      }
    }
    items.value = failed
    importing.value = false
    if (withTriage.value) {
      const request = instructions.value.trim() || undefined
      for (const document of created.filter(hasTriageContent)) triage.enqueue(projectId, document, request)
    }
    if (failed.length === 0) onImported(created)
  }

  return { dragging, reviewing, triageable, isKnown, items, withTriage, instructions, importing, error, confirm, cancel }
}
