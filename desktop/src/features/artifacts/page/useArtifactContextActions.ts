import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { savePrototypeZip } from '../../prototype/prototypeExport'
import { useFeed } from '../../team/useFeed'
import { fetchArtifact, planArtifactId, savePlanMarkdown, type ArtifactDocument } from '../artifactApi'
import { useArtifacts } from '../useArtifacts'
import type { CatalogEntry } from './catalogEntry'

const PROTOTYPE_KIND = 'prototipo'
const FALLBACK_FILE_NAME = 'artifact'
const UNSAFE_FILE_CHARS = /[\\/:*?"<>|]+/g

interface ContextHandlers {
  openEntry: (entry: CatalogEntry) => void
  closeIfOpen: (...ids: string[]) => void
  edit: (document: ArtifactDocument) => void
}

function artifactIdOf(entry: CatalogEntry): string {
  return entry.plan ? planArtifactId(entry.id) : entry.id
}

function fileNameOf(entry: CatalogEntry): string {
  return `${(entry.title || entry.id).replace(UNSAFE_FILE_CHARS, '-').trim() || FALLBACK_FILE_NAME}.md`
}

// Menu de contexto de um cartão: abrir, copiar menção, editar, exportar, arquivar e excluir.
export function useArtifactContextActions(handlers: ContextHandlers) {
  const { t } = useI18n()
  const artifacts = useArtifacts()
  const feed = useFeed()
  const menu = ref<{ x: number; y: number; entry: CatalogEntry } | null>(null)

  watch(
    () => artifacts.error,
    (message) => {
      if (!message) return
      feed.notify(message)
      artifacts.clearFeedback()
    },
    { immediate: true },
  )

  function openAt(event: MouseEvent, entry: CatalogEntry): void {
    menu.value = { x: event.clientX, y: event.clientY, entry }
  }

  // Cada ação fecha o menu antes de agir, para um diálogo aberto por ela não ficar atrás dele.
  function take(): CatalogEntry | undefined {
    const entry = menu.value?.entry
    menu.value = null
    return entry
  }

  function open(): void {
    const entry = take()
    if (entry) handlers.openEntry(entry)
  }

  async function copyMention(): Promise<void> {
    const entry = take()
    if (!entry) return
    try {
      await navigator.clipboard.writeText(`[${entry.title}](artifact:${artifactIdOf(entry)})`)
      feed.notify(t('artifacts.contextMenu.mentionCopied'))
    } catch {
      feed.notify(t('artifacts.contextMenu.copyFailed'))
    }
  }

  async function rename(): Promise<void> {
    const entry = take()
    if (!entry?.document) return
    const next = window.prompt(t('artifacts.contextMenu.renamePrompt'), entry.title)?.trim()
    if (!next || next === entry.title) return
    await artifacts.save(entry.document.id, { title: next })
  }

  async function edit(): Promise<void> {
    const entry = take()
    if (!entry?.document || artifacts.loadedProjectId === null) return
    try {
      handlers.edit(await fetchArtifact(artifacts.loadedProjectId, entry.document.id))
    } catch (cause) {
      feed.notify(String(cause))
    }
  }

  async function exportEntry(): Promise<void> {
    const entry = take()
    if (!entry) return
    try {
      if (entry.document?.kind === PROTOTYPE_KIND) await exportPrototype(entry.document)
      else await exportMarkdown(entry)
    } catch (cause) {
      feed.notify(String(cause))
    }
  }

  async function exportPrototype(document: Pick<ArtifactDocument, 'id' | 'title'>): Promise<void> {
    if (artifacts.loadedProjectId === null) return
    const result = await savePrototypeZip(artifacts.loadedProjectId, document)
    if (result) feed.notify(t('prototype.exported', { path: result.path, count: result.files.length }))
  }

  async function exportMarkdown(entry: CatalogEntry): Promise<void> {
    if (entry.plan) return void (await savePlanMarkdown(fileNameOf(entry), entry.plan.item.plan ?? ''))
    if (!entry.document || artifacts.loadedProjectId === null) return
    const doc = await fetchArtifact(artifacts.loadedProjectId, entry.document.id)
    const header = `# ${doc.title}\n\n${doc.summary ? `> ${doc.summary}\n\n` : ''}`
    await savePlanMarkdown(fileNameOf(entry), `${header}${doc.body}`)
  }

  async function toggleArchived(): Promise<void> {
    const entry = take()
    if (entry) await artifacts.setArchived(artifactIdOf(entry), !entry.archivedAt)
  }

  async function remove(): Promise<void> {
    const entry = take()
    if (!entry) return
    handlers.closeIfOpen(entry.id, artifactIdOf(entry))
    await artifacts.remove(artifactIdOf(entry))
  }

  return { menu, openAt, close: () => (menu.value = null), open, copyMention, rename, edit, exportEntry, toggleArchived, remove }
}
