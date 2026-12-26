<script setup lang="ts">
import { MessageSquare, PanelRight, Share2 } from 'lucide-vue-next'
import { computed, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiMarker from '../../ui/UiMarker.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useFeed } from '../team/useFeed'
import { DEFAULT_JITTER, sketchLine } from '../../ui/sketch/sketchPath'
import { tagLabel, tagMarkerTone } from '../backlog/tags'
import { useProjects } from '../projects/useProjects'
import { agentName } from '../team/agents'
import MarkdownText from '../team/MarkdownText.vue'
import AudioTranscriptPanel from '../transcription/AudioTranscriptPanel.vue'
import { openArtifactFile, persistArtifactFile, revealArtifactFile, type ArtifactDocument } from './artifactApi'
import { WRAP_CLASSES } from './artifactCardClasses'
import ArtifactDocumentOptionsMenu from './document/ArtifactDocumentOptionsMenu.vue'
import ArtifactDocumentTabs from './document/ArtifactDocumentTabs.vue'
import ArtifactLinkSource from './document/ArtifactLinkSource.vue'
import ArtifactTriageButton from './document/ArtifactTriageButton.vue'
import ArtifactFormatToolbar from './document/ArtifactFormatToolbar.vue'
import ArtifactVersionsPanel from './document/ArtifactVersionsPanel.vue'
import { useArtifactDocumentState } from './document/useArtifactDocumentState'
import { isTextArtifact } from './artifactEditing'
import { fileNameOf, fileUrlOf, isTemporaryArtifactPath, mediaKindOf } from './preview/artifactMedia'
import { useArtifactChangeRequest } from './useArtifactChangeRequest'
import { useArtifacts } from './useArtifacts'
import { useSidePanel } from '../sidePanel/useSidePanel'

const MARGIN_HEIGHT = 400
const MARGIN_SEED = 4
// A margem de caderno é um traço vertical que estica com a folha; o desenho cabe numa altura fixa.
const MARGIN_PATH = sketchLine(4, 0, 4, MARGIN_HEIGHT, MARGIN_SEED, DEFAULT_JITTER)
const SHEET_CLASSES =
  'relative mx-auto flex w-full min-w-0 max-w-5xl flex-col gap-5 rounded-sm border border-line bg-surface py-6 pr-8 pl-14 shadow-paper max-sm:px-4 max-sm:py-4'
const MARGIN_CLASSES = 'pointer-events-none absolute inset-y-0 left-9 h-full w-2 overflow-visible text-danger opacity-40 max-sm:hidden'
const HEADER_ICON_BUTTON_CLASSES = `grid size-7 shrink-0 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`
const TITLE_CLASSES = `text-card-title text-ink ${WRAP_CLASSES}`

const props = defineProps<{ document: ArtifactDocument; kindLabel: string }>()
const emit = defineEmits<{ edit: []; removed: []; back: []; openDocument: [id: string]; editing: [active: boolean] }>()

const { t, locale } = useI18n()
const artifacts = useArtifacts()
const sidePanel = useSidePanel()
const projects = useProjects()
const feed = useFeed()
const docRef = toRef(props, 'document')
const state = useArtifactDocumentState(docRef, (id) => emit('openDocument', id))
watch(state.inlineEditing, (active) => emit('editing', active))
// Uma leitura recusada deixa o checkbox marcado no navegador; trocar a chave refaz o HTML a partir do documento.
const renderKey = ref(0)
const confirmDelete = ref(false)

const currentGroupName = computed(() => {
  if (!props.document.groupId) return null
  return artifacts.groups.find((group) => group.id === props.document.groupId)?.name ?? null
})

const fileKind = computed(() => mediaKindOf(props.document.filePath))
const editable = computed(() => isTextArtifact(props.document))
const { requestChange } = useArtifactChangeRequest()
const fileUrl = computed(() => fileUrlOf(props.document.filePath))
const fileName = computed(() => fileNameOf(props.document.filePath))
const isTempFile = computed(() => isTemporaryArtifactPath(props.document.filePath))
const persistingFile = ref(false)

async function persistFile(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || persistingFile.value) return
  persistingFile.value = true
  try {
    await persistArtifactFile(projectId, props.document.id)
    await artifacts.load(projectId)
    await artifacts.reloadCurrent()
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  } finally {
    persistingFile.value = false
  }
}

async function changeGroup(event: Event): Promise<void> {
  const value = (event.target as HTMLSelectElement).value
  await artifacts.assignGroup([props.document.id], value === '' ? null : value)
}

async function openFile(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  try {
    await openArtifactFile(projectId, props.document.id)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

async function revealFile(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  try {
    await revealArtifactFile(projectId, props.document.id)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

const author = computed(() => (props.document.author ? agentName(props.document.author) : t('artifacts.document.anonymousAuthor')))
const created = computed(() => new Date(props.document.createdAt).toLocaleString(locale.value))
const updated = computed(() => new Date(props.document.updatedAt).toLocaleString(locale.value))

async function toggle(index: number, done: boolean): Promise<void> {
  await artifacts.toggleCheck(props.document.id, index, done)
  renderKey.value += 1
}

async function remove(): Promise<void> {
  confirmDelete.value = false
  if (await artifacts.remove(props.document.id)) emit('removed')
}
</script>

<template>
  <article :class="SHEET_CLASSES" :aria-label="t('artifacts.document.ariaLabel', { title: document.title })">
    <svg :class="MARGIN_CLASSES" :viewBox="`0 0 8 ${MARGIN_HEIGHT}`" preserveAspectRatio="none" fill="none" stroke="currentColor" aria-hidden="true">
      <path :d="MARGIN_PATH" stroke-width="1.2" stroke-linecap="round" vector-effect="non-scaling-stroke" />
    </svg>

    <header class="flex min-w-0 flex-col gap-3">
      <div class="sticky top-0 z-10 flex flex-wrap items-center justify-between gap-2 border-b border-line bg-surface/95 py-2.5 backdrop-blur-xs">
        <nav class="flex min-w-0 flex-wrap items-center gap-1.5 text-caption text-muted" :aria-label="t('artifacts.document.breadcrumbAria')">
          <button type="button" class="cursor-pointer rounded-sm px-1 py-0.5 hover:bg-hover hover:text-ink" @click="emit('back')">
            {{ t('nav.canvas') }}
          </button>
          <span aria-hidden="true">/</span>
          <template v-if="currentGroupName">
            <button type="button" class="cursor-pointer rounded-sm px-1 py-0.5 hover:bg-hover hover:text-ink" @click="emit('back')">
              {{ currentGroupName }}
            </button>
            <span aria-hidden="true">/</span>
          </template>
          <span class="truncate font-medium text-ink">{{ kindLabel }} · <span class="font-mono text-tiny">{{ document.id }}</span></span>
        </nav>

        <div class="flex shrink-0 flex-wrap items-center gap-1.5">
          <span
            v-if="isTempFile"
            class="inline-flex items-center gap-1.5 rounded-full bg-warn-soft px-2 py-0.5 text-tiny font-medium text-warn-text"
            data-testid="artifact-temp-badge"
          >
            {{ t('artifacts.cardPreview.temporary') }}
          </span>
          <UiButton
            v-if="isTempFile"
            variant="primary"
            size="sm"
            :disabled="persistingFile"
            data-testid="artifact-persist-file"
            @press="persistFile"
          >
            {{ persistingFile ? t('artifacts.cardPreview.saving') : t('artifacts.cardPreview.saveToArtifacts') }}
          </UiButton>
          <span v-else class="inline-flex items-center gap-1.5 px-1.5 text-tiny text-muted" data-testid="artifact-save-status">
            <span class="size-1.5 rounded-full bg-ok" aria-hidden="true" />
            {{ artifacts.saving ? t('common.saving') : t('artifacts.document.savedStatus') }}
          </span>
          <select
            v-if="artifacts.groups.length > 0"
            :value="document.groupId ?? ''"
            :disabled="artifacts.saving"
            :aria-label="t('artifacts.editor.groupLabel')"
            data-testid="artifact-document-group"
            class="h-8 cursor-pointer rounded-md border border-line bg-surface px-2 text-small text-ink disabled:cursor-not-allowed"
            @change="changeGroup"
          >
            <option value="">{{ t('artifacts.groups.none') }}</option>
            <option v-for="group in artifacts.groups" :key="group.id" :value="group.id">
              {{ group.name }}
            </option>
          </select>
          <UiTooltip :text="t('workspaceTree.pinInPanel')">
            <button
              type="button"
              :disabled="artifacts.saving"
              data-testid="artifact-pin-panel"
              :aria-label="t('workspaceTree.pinInPanel')"
              :class="HEADER_ICON_BUTTON_CLASSES"
              @click="void sidePanel.openArtifact(document.id)"
            >
              <UiIcon :icon="PanelRight" :size="14" />
            </button>
          </UiTooltip>
          <UiTooltip :text="t('artifacts.document.share')">
            <button
              type="button"
              :disabled="artifacts.saving"
              data-testid="artifact-share"
              :aria-label="t('artifacts.document.share')"
              :class="HEADER_ICON_BUTTON_CLASSES"
              @click="state.copyArtifactLink"
            >
              <UiIcon :icon="Share2" :size="14" />
            </button>
          </UiTooltip>
          <UiTooltip :text="t('artifacts.document.conversation')">
            <button
              type="button"
              data-testid="artifact-open-conversation"
              :aria-label="t('artifacts.document.conversation')"
              :class="HEADER_ICON_BUTTON_CLASSES"
              @click="state.goToConversation"
            >
              <UiIcon :icon="MessageSquare" :size="14" />
            </button>
          </UiTooltip>
          <UiButton v-if="editable" variant="quiet" size="sm" :disabled="artifacts.saving" data-testid="artifact-edit" @press="emit('edit')">
            {{ t('common.edit') }}
          </UiButton>
          <UiButton v-else variant="quiet" size="sm" data-testid="artifact-request-change" @press="requestChange(document)">
            {{ t('artifacts.document.requestChange') }}
          </UiButton>
          <ArtifactDocumentOptionsMenu
            :busy="artifacts.saving"
            :exporting="state.exporting.value"
            @export="state.exportDocument"
            @versions="state.openVersions(false)"
            @save-version="state.openVersions(true)"
            @copy-link="state.copyArtifactLink"
            @duplicate="state.duplicateCurrent"
            @show-in-artifacts="emit('back')"
            @shortcuts="state.showShortcuts.value = !state.showShortcuts.value"
            @delete="confirmDelete = true"
          />
        </div>
      </div>

      <div v-if="confirmDelete" class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-danger/40 bg-surface-2 px-3 py-2 text-small">
        <span class="text-ink">{{ t('artifacts.document.deleteMessage') }}</span>
        <div class="flex items-center gap-2">
          <UiButton variant="quiet" size="sm" @press="confirmDelete = false">{{ t('common.cancel') }}</UiButton>
          <UiButton variant="danger" size="sm" :disabled="artifacts.saving" data-testid="artifact-confirm-delete" @press="remove">
            {{ t('artifacts.document.deleteConfirm') }}
          </UiButton>
        </div>
      </div>

      <div v-if="state.showShortcuts.value" class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-small text-muted">
        <span>{{ t('artifacts.document.shortcutsHint') }}</span>
        <UiButton variant="quiet" size="sm" @press="state.showShortcuts.value = false">{{ t('common.close') }}</UiButton>
      </div>

      <div class="min-w-0">
        <h3 :class="TITLE_CLASSES">{{ document.title }}</h3>
        <UiHandLine class="h-1.5 w-full max-w-40 text-graphite" />
      </div>

      <p class="text-small text-muted">{{ t('artifacts.document.meta', { author, created, updated }) }}</p>
      <p v-if="document.summary" :class="['whitespace-pre-wrap text-body text-ink', WRAP_CLASSES]">{{ document.summary }}</p>
      <div v-if="document.tags.length" class="flex flex-wrap gap-1.5">
        <UiMarker v-for="tag in document.tags" :key="tag" :tone="tagMarkerTone(tag)" class="text-meta">{{ tagLabel(tag) }}</UiMarker>
      </div>
    </header>

    <ArtifactLinkSource v-if="document.sourceUrl" :document="document" />

    <ArtifactVersionsPanel
      v-if="state.versionsOpen.value"
      :versions="state.versions.value"
      :loading="state.loadingVersions.value"
      :saving="state.savingVersion.value"
      :show-save-input="state.showSaveVersionInput.value"
      @close="state.versionsOpen.value = false"
      @save="state.saveVersion"
      @restore="state.restoreVersion"
    />

    <ArtifactDocumentTabs
      :tabs="state.resolvedTabs.value"
      :active-tab-id="state.activeTabId.value"
      :disabled="artifacts.saving"
      @select="state.selectTab"
      @add="state.addTab"
      @rename="state.renameTab"
      @remove="state.removeTab"
    />

    <div class="flex flex-wrap items-center justify-between gap-2">
      <ArtifactFormatToolbar v-if="state.inlineEditing.value" @apply="state.applyFormat" />
      <div class="ml-auto flex items-center gap-1.5">
        <template v-if="state.inlineEditing.value">
          <UiButton variant="quiet" size="sm" :disabled="artifacts.saving" @press="state.cancelInlineEdit">
            {{ t('common.cancel') }}
          </UiButton>
          <UiButton variant="primary" size="sm" :disabled="artifacts.saving" data-testid="artifact-inline-save" @press="state.saveInlineEdit">
            {{ t('common.save') }}
          </UiButton>
        </template>
        <template v-else>
          <ArtifactTriageButton :document="document" />
          <UiButton v-if="editable" variant="quiet" size="sm" :disabled="artifacts.saving" data-testid="artifact-inline-edit" @press="state.startInlineEdit">
            {{ t('artifacts.document.editTabContent') }}
          </UiButton>
        </template>
      </div>
    </div>

    <section v-if="document.filePath" :aria-label="t('artifacts.document.referencedFileAria')" class="flex min-w-0 flex-col gap-3 rounded-md border border-line bg-surface-2 p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="min-w-0 flex-1">
          <p class="truncate text-control font-medium text-ink" :title="fileName">{{ fileName }}</p>
          <p class="truncate font-mono text-tiny text-muted" :title="document.filePath">{{ document.filePath }}</p>
        </div>
        <div class="flex shrink-0 flex-wrap gap-2">
          <UiButton variant="quiet" size="sm" @press="openFile">{{ t('artifacts.document.openFile') }}</UiButton>
          <UiButton variant="quiet" size="sm" @press="revealFile">{{ t('artifacts.document.revealFile') }}</UiButton>
        </div>
      </div>
      <video v-if="fileKind === 'video'" :src="fileUrl" controls preload="metadata" class="max-h-96 w-full rounded-sm bg-ink/5" />
      <img v-else-if="fileKind === 'image'" :src="fileUrl" :alt="document.title" class="max-h-96 max-w-full rounded-sm object-contain" />
      <div v-else-if="fileKind === 'audio'" class="flex flex-col gap-3">
        <audio :src="fileUrl" controls class="w-full" />
        <AudioTranscriptPanel :file-path="document.filePath" :media-url="fileUrl" />
      </div>
      <iframe
        v-else-if="fileKind === 'pdf'"
        :src="fileUrl"
        :title="document.title"
        class="h-[32rem] w-full rounded-sm border border-line bg-surface"
      />
      <p v-else class="text-small text-muted">{{ t('artifacts.document.fileMissingPreview') }}</p>
    </section>

    <section :aria-label="t('artifacts.document.contentAria')" class="min-w-0">
      <textarea
        v-if="state.inlineEditing.value"
        v-model="state.draftBody.value"
        rows="14"
        class="w-full resize-y rounded-md border border-line bg-paper p-3 font-mono text-small text-ink focus:border-accent focus:outline-none"
        data-testid="artifact-inline-textarea"
        @keydown.ctrl.s.prevent="state.saveInlineEdit"
      />
      <MarkdownText v-else-if="state.activeBody.value.trim()" :key="`${state.activeTabId.value}-${renderKey}`" :text="state.activeBody.value" :base-path="document.filePath || undefined" tasks github-html @toggle="toggle" />
      <p v-else-if="!document.filePath" class="text-small text-muted">{{ t('artifacts.document.emptyBody') }}</p>
    </section>
  </article>
</template>
