import { computed, ref, watch, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useProjects } from '../../projects/useProjects'
import { useFeed } from '../../team/useFeed'
import {
  duplicateArtifact,
  fetchArtifactVersions,
  restoreArtifactVersion,
  saveArtifactVersion,
  savePlanMarkdown,
  type ArtifactDocument,
  type ArtifactTab,
  type ArtifactVersion,
} from '../artifactApi'
import { useArtifacts } from '../useArtifacts'
import type { FormatAction } from './ArtifactFormatToolbar.vue'

const MAIN_TAB_ID = 'main'

function slugifyFileName(doc: ArtifactDocument): string {
  const slug = doc.title
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
  return `${slug || doc.id}.md`
}

function artifactToMarkdown(doc: ArtifactDocument, tabs: ArtifactTab[]): string {
  const sections: string[] = [`# ${doc.title}`]
  if (doc.summary.trim()) sections.push(`> ${doc.summary.trim()}`)
  if (tabs.length > 1) {
    for (const tab of tabs) {
      sections.push(`## ${tab.title}\n\n${tab.body.trim()}`)
    }
  } else if (doc.body.trim()) {
    sections.push(doc.body.trim())
  }
  return `${sections.join('\n\n')}\n`
}

function applyMarkdownAction(text: string, action: FormatAction): string {
  const prefix = text.endsWith('\n') || text === '' ? '' : '\n'
  switch (action) {
    case 'h1': return `${text}${prefix}# `
    case 'h2': return `${text}${prefix}## `
    case 'bold': return `${text}**texto**`
    case 'italic': return `${text}*texto*`
    case 'strike': return `${text}~~texto~~`
    case 'ul': return `${text}${prefix}- `
    case 'ol': return `${text}${prefix}1. `
    case 'check': return `${text}${prefix}- [ ] `
    case 'code': return `${text}\`codigo\``
    case 'link': return `${text}[titulo](https://)`
    case 'table': return `${text}${prefix}| Coluna 1 | Coluna 2 |\n| --- | --- |\n| Valor 1 | Valor 2 |\n`
  }
}

export function useArtifactDocumentState(
  doc: Ref<ArtifactDocument>,
  onOpenDocument: (id: string) => void,
) {
  const { t } = useI18n()
  const artifacts = useArtifacts()
  const projects = useProjects()
  const feed = useFeed()
  const navigation = useNavigation()

  const activeTabId = ref(MAIN_TAB_ID)
  const inlineEditing = ref(false)
  const draftBody = ref('')
  const exporting = ref(false)
  const versionsOpen = ref(false)
  const showSaveVersionInput = ref(false)
  const loadingVersions = ref(false)
  const savingVersion = ref(false)
  const versions = ref<ArtifactVersion[]>([])
  const showShortcuts = ref(false)

  const resolvedTabs = computed<ArtifactTab[]>(() => {
    const raw = doc.value.tabs ?? []
    if (raw.length > 0) return raw
    return [{ id: MAIN_TAB_ID, title: t('artifacts.document.tabs.mainTab'), body: doc.value.body }]
  })

  const activeTab = computed(
    () => resolvedTabs.value.find((tab) => tab.id === activeTabId.value) ?? resolvedTabs.value[0],
  )

  const activeBody = computed(() => activeTab.value?.body ?? doc.value.body)

  watch(
    () => doc.value.id,
    () => {
      activeTabId.value = resolvedTabs.value[0]?.id ?? MAIN_TAB_ID
      inlineEditing.value = false
      versionsOpen.value = false
      showShortcuts.value = false
    },
    { immediate: true },
  )

  watch(resolvedTabs, (tabs) => {
    if (!tabs.some((tab) => tab.id === activeTabId.value)) {
      activeTabId.value = tabs[0]?.id ?? MAIN_TAB_ID
    }
  })

  function selectTab(id: string): void {
    if (inlineEditing.value) cancelInlineEdit()
    activeTabId.value = id
  }

  async function persistTabs(nextTabs: ArtifactTab[]): Promise<void> {
    const primaryBody = nextTabs[0]?.body ?? doc.value.body
    await artifacts.save(doc.value.id, {
      body: primaryBody,
      tabs: nextTabs,
      expectedUpdatedAt: doc.value.updatedAt,
    })
  }

  async function addTab(title: string): Promise<void> {
    const newId = `tab-${Date.now()}`
    const nextTabs = [...resolvedTabs.value, { id: newId, title, body: '' }]
    await persistTabs(nextTabs)
    activeTabId.value = newId
    startInlineEdit()
  }

  async function renameTab(id: string, title: string): Promise<void> {
    const nextTabs = resolvedTabs.value.map((tab) => (tab.id === id ? { ...tab, title } : tab))
    await persistTabs(nextTabs)
  }

  async function removeTab(id: string): Promise<void> {
    if (resolvedTabs.value.length <= 1) return
    const nextTabs = resolvedTabs.value.filter((tab) => tab.id !== id)
    await persistTabs(nextTabs)
    if (activeTabId.value === id) activeTabId.value = nextTabs[0].id
  }

  function startInlineEdit(): void {
    draftBody.value = activeBody.value
    inlineEditing.value = true
  }

  function cancelInlineEdit(): void {
    inlineEditing.value = false
    draftBody.value = ''
  }

  function applyFormat(action: FormatAction): void {
    if (!inlineEditing.value) startInlineEdit()
    draftBody.value = applyMarkdownAction(draftBody.value, action)
  }

  async function saveInlineEdit(): Promise<void> {
    const currentTabs = resolvedTabs.value
    if ((doc.value.tabs?.length ?? 0) > 0 || currentTabs.length > 1) {
      const nextTabs = currentTabs.map((tab) =>
        tab.id === activeTab.value.id ? { ...tab, body: draftBody.value } : tab,
      )
      await persistTabs(nextTabs)
    } else {
      await artifacts.save(doc.value.id, {
        body: draftBody.value,
        expectedUpdatedAt: doc.value.updatedAt,
      })
    }
    inlineEditing.value = false
  }

  async function exportDocument(): Promise<void> {
    if (exporting.value) return
    exporting.value = true
    try {
      const path = await savePlanMarkdown(slugifyFileName(doc.value), artifactToMarkdown(doc.value, resolvedTabs.value))
      if (path) feed.notify(t('artifacts.document.exportedNotice', { path }))
    } catch (error) {
      feed.notify(error instanceof Error ? error.message : String(error))
    } finally {
      exporting.value = false
    }
  }

  async function loadVersions(): Promise<void> {
    const projectId = projects.selected?.id
    if (!projectId) return
    loadingVersions.value = true
    try {
      versions.value = await fetchArtifactVersions(projectId, doc.value.id)
    } catch (error) {
      feed.notify(error instanceof Error ? error.message : String(error))
    } finally {
      loadingVersions.value = false
    }
  }

  async function openVersions(withSaveInput = false): Promise<void> {
    versionsOpen.value = true
    showSaveVersionInput.value = withSaveInput
    await loadVersions()
  }

  async function saveVersion(label: string): Promise<void> {
    const projectId = projects.selected?.id
    if (!projectId) return
    savingVersion.value = true
    try {
      await saveArtifactVersion(projectId, doc.value.id, label || undefined, 'user')
      feed.notify(t('artifacts.document.versions.savedNotice'))
      showSaveVersionInput.value = false
      await loadVersions()
    } catch (error) {
      feed.notify(error instanceof Error ? error.message : String(error))
    } finally {
      savingVersion.value = false
    }
  }

  async function restoreVersion(versionId: number): Promise<void> {
    const projectId = projects.selected?.id
    if (!projectId) return
    savingVersion.value = true
    try {
      await restoreArtifactVersion(projectId, doc.value.id, versionId)
      await artifacts.openDocument(doc.value.id)
      feed.notify(t('artifacts.document.versions.restoredNotice'))
      versionsOpen.value = false
    } catch (error) {
      feed.notify(error instanceof Error ? error.message : String(error))
    } finally {
      savingVersion.value = false
    }
  }

  async function duplicateCurrent(): Promise<void> {
    const projectId = projects.selected?.id
    if (!projectId) return
    try {
      const copy = await duplicateArtifact(projectId, doc.value.id)
      await artifacts.reloadIfCurrent(projectId)
      feed.notify(t('artifacts.document.duplicatedNotice', { title: copy.title }))
      onOpenDocument(copy.id)
    } catch (error) {
      feed.notify(error instanceof Error ? error.message : String(error))
    }
  }

  async function copyArtifactLink(): Promise<void> {
    try {
      await navigator.clipboard.writeText(`@${doc.value.id}`)
      feed.notify(t('artifacts.document.copiedLinkNotice'))
    } catch {
      feed.notify(`@${doc.value.id}`)
    }
  }

  function goToConversation(): void {
    navigation.openConversation()
  }

  return {
    activeTabId,
    resolvedTabs,
    activeBody,
    inlineEditing,
    draftBody,
    exporting,
    versionsOpen,
    showSaveVersionInput,
    loadingVersions,
    savingVersion,
    versions,
    showShortcuts,
    selectTab,
    addTab,
    renameTab,
    removeTab,
    startInlineEdit,
    cancelInlineEdit,
    applyFormat,
    saveInlineEdit,
    exportDocument,
    openVersions,
    saveVersion,
    restoreVersion,
    duplicateCurrent,
    copyArtifactLink,
    goToConversation,
  }
}
