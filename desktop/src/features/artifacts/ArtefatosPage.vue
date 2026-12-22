<script setup lang="ts">
import { ArrowLeft, FileText, FolderPlus, LayoutTemplate, MessageSquare, Upload } from 'lucide-vue-next'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { usePrototypeEditor } from '../prototype/usePrototypeEditor'
import { DOT_GRID_CLASSES } from '../../ui/dotGrid'
import { TOOLBAR_BUTTON_CLASSES } from '../../ui/handDrawn'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useProjects } from '../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'
import type { ArtifactDocument } from './artifactApi'
import ArtifactContextMenu from './ArtifactContextMenu.vue'
import ArtifactDocumentView from './ArtifactDocumentView.vue'
import PrototypeCanvasView from '../prototype/PrototypeCanvasView.vue'
import ArtifactEditorDialog from './ArtifactEditorDialog.vue'
import type { ArtifactGroupId } from './artifactBrowse'
import { groupLabel, kindTabLabel } from './artifactsCopy'
import { documentKindOf, FILES_SECTION } from './page/documentSection'
import ArtifactGroupSection from './page/ArtifactGroupSection.vue'
import ArtifactGroupsBar from './page/ArtifactGroupsBar.vue'
import { ALL_GROUPS_FILTER } from './page/artifactGroupFilter'
import ArtifactsToolbar from './page/ArtifactsToolbar.vue'
import { useArtifactBrowse } from './page/useArtifactBrowse'
import { useArtifactCatalog } from './page/useArtifactCatalog'
import { useArtifactContextActions } from './page/useArtifactContextActions'
import { useEntryPresentation } from './page/useEntryPresentation'
import { useOpenedArtifact } from './page/useOpenedArtifact'
import PlanArtifact from './PlanArtifact.vue'
import PlanImportDialog from './PlanImportDialog.vue'
import { isTextArtifact } from './artifactEditing'
import { useArtifacts } from './useArtifacts'

const PROTOTYPE_KIND = 'prototipo'
const PAGE_CLASSES = `flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-hidden ${PAGE_INSET_CLASSES}`
// O canvas do protótipo já tem pan e zoom: ocupa a página inteira, sem margem, cabeçalho nem rolagem própria.
const FULL_BLEED_PAGE_CLASSES = 'relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden'
const FLOATING_BACK_CLASSES = 'absolute top-3 z-20'
const FLOATING_BACK_MARGIN_REM = 1
const ARCHIVED_SECTION = 'archived'

const { t } = useI18n()
const artifacts = useArtifacts()
const projects = useProjects()
const navigation = useNavigation()
const prototypeEditor = usePrototypeEditor()
const drafts = useConversationDrafts()
const feed = useFeed()
const { kindLabelOf } = useEntryPresentation()
const groupFilter = ref<string>(ALL_GROUPS_FILTER)
const creatingGroup = ref(false)
const { filter, filterOptions, plans, documents, total, catalog, inTab } = useArtifactCatalog()
const browse = useArtifactBrowse({ catalog, inTab, groupFilter })
const { view, showArchived, groups, archivedEntries, filtering, showGroupTitles, stateOptions, stateModel } = browse
const opened = useOpenedArtifact(plans, groupFilter)
const { openedPlan, openedDocument, viewingDocument } = opened
const fullBleedPrototype = computed(() => viewingDocument.value && openedDocument.value?.kind === 'prototipo')
const showGroupsBar = computed(() => artifacts.groups.length > 0 || creatingGroup.value)
const editor = ref<{ document?: ArtifactDocument } | null>(null)
const importing = ref(false)
const actions = useArtifactContextActions({
  openEntry: opened.openEntry,
  closeIfOpen: (...ids) => {
    if (opened.isOpen(...ids)) opened.back()
  },
  edit: (document) => (editor.value = { document }),
})

// Aberto a partir de outra página (ex.: preview na conversa), o Back devolve para ela em vez de cair na lista.
function goBack(): void {
  const origin = navigation.takeArtifactReturnPage()
  opened.back()
  if (origin !== null) navigation.goTo(origin)
}

function sectionLabel(id: string): string {
  if (id === FILES_SECTION) return t('artifacts.filesSection')
  const kind = documentKindOf(id)
  if (kind === null) return groupLabel(id as ArtifactGroupId)
  return kindTabLabel(kind, artifacts.kinds.find((info) => info.kind === kind)?.label ?? kind)
}

function imported(itemId: string): void {
  importing.value = false
  opened.openPlan(itemId)
}

function importedDocument(documentId: string): void {
  importing.value = false
  opened.openDocument(documentId)
}

function openEdit(): void {
  if (artifacts.current) editor.value = { document: artifacts.current }
}

function saved(document: ArtifactDocument): void {
  const created = editor.value?.document === undefined
  editor.value = null
  if (!created) return
  opened.openDocument(document.id)
  // O pedido digitado na criação segue para o agente pela barra, que já roteia ao agente do protótipo.
  if (document.kind === PROTOTYPE_KIND && document.summary) {
    drafts.prefill(composerDraftKey('bar', projects.selected?.id ?? null, feed.screen), t('prototype.request.create', { prompt: document.summary }))
  }
}
</script>

<template>
  <section :class="fullBleedPrototype ? FULL_BLEED_PAGE_CLASSES : PAGE_CLASSES">
    <button
      v-if="fullBleedPrototype"
      type="button"
      :class="[TOOLBAR_BUTTON_CLASSES, FLOATING_BACK_CLASSES]"
      :style="{ right: `${FLOATING_BACK_MARGIN_REM + prototypeEditor.sidePanelRem}rem` }"
      data-testid="artifacts-back"
      @click="goBack"
    >
      <UiIcon :icon="ArrowLeft" :size="14" class="shrink-0 text-muted" />
      <span>{{ t('common.back') }}</span>
    </button>
    <div v-else-if="openedPlan || viewingDocument" class="flex shrink-0 items-center justify-between gap-2">
      <button
        type="button"
        :class="TOOLBAR_BUTTON_CLASSES"
        :data-testid="viewingDocument ? 'artifacts-back' : 'artifacts-plan-back'"
        @click="goBack"
      >
        <UiIcon :icon="ArrowLeft" :size="14" class="shrink-0 text-muted" />
        <span>{{ t('common.back') }}</span>
      </button>
    </div>

    <div :class="fullBleedPrototype ? 'flex min-h-0 flex-1' : 'flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto'">
      <template v-if="openedPlan">
        <PlanArtifact :key="openedPlan.item.id" :item="openedPlan.item" :proposal="openedPlan.proposal" :state="openedPlan.state" :stages="openedPlan.stages" @removed="opened.back" />
      </template>

      <template v-else-if="viewingDocument">
        <div v-if="fullBleedPrototype && openedDocument" class="flex min-h-0 flex-1 overflow-hidden">
          <PrototypeCanvasView :document="openedDocument" placement="main" @updated="artifacts.replaceCurrent" />
        </div>
        <ArtifactDocumentView
          v-else-if="openedDocument"
          :document="openedDocument"
          :kind-label="kindLabelOf(openedDocument.kind)"
          @edit="openEdit"
          @removed="opened.back"
          @back="goBack"
          @open-document="opened.openDocument"
        />
        <p v-else-if="artifacts.opening" class="text-small text-muted">{{ t('artifacts.opening') }}</p>
      </template>

      <template v-else>
      <ArtifactsToolbar v-model:filter="filter" v-model:state="stateModel" v-model:view="view" :filter-options="filterOptions" :state-options="stateOptions">
        <template #actions>
          <UiTooltip v-if="!showGroupsBar" :text="t('artifacts.groups.new')">
            <UiButton
              variant="quiet"
              size="sm"
              class="px-2"
              :disabled="!projects.selected || artifacts.saving"
              :aria-label="t('artifacts.groups.new')"
              data-testid="artifact-group-new"
              @press="creatingGroup = true"
            >
              <UiIcon :icon="FolderPlus" :size="14" />
            </UiButton>
          </UiTooltip>
          <UiTooltip :text="t('artifacts.import.button')">
            <UiButton
              variant="quiet"
              size="sm"
              class="px-2"
              data-testid="plan-import-open-dialog"
              :aria-label="t('artifacts.import.button')"
              :disabled="!projects.selected"
              @press="importing = true"
            >
              <UiIcon :icon="Upload" :size="14" />
            </UiButton>
          </UiTooltip>
          <UiCreateButton :disabled="!projects.selected" data-testid="artifacts-new" @press="editor = {}">{{ t('artifacts.newArtifact') }}</UiCreateButton>
        </template>
      </ArtifactsToolbar>
      <ArtifactGroupsBar v-if="showGroupsBar" v-model="groupFilter" v-model:creating="creatingGroup" :documents="documents" />

      <div class="relative flex flex-1 flex-col">
        <div aria-hidden="true" :class="DOT_GRID_CLASSES" />
        <div v-if="groups.length || archivedEntries.length" class="relative flex flex-col gap-5">
          <ArtifactGroupSection
            v-for="group in groups"
            :key="group.id"
            :section-id="group.id"
            :label="sectionLabel(group.id)"
            :entries="group.entries"
            :layout="view.layout"
            :collapsible="browse.isCollapsible(group.id)"
            :open="browse.groupOpen(group.id)"
            :toggle-disabled="filtering"
            :show-title="showGroupTitles"
            @toggle="view.doneOpen = !view.doneOpen"
            @open-entry="opened.openEntry"
            @menu="actions.openAt"
          />
          <ArtifactGroupSection
            v-if="archivedEntries.length"
            :section-id="ARCHIVED_SECTION"
            :label="t('artifacts.archivedSection')"
            :entries="archivedEntries"
            :layout="view.layout"
            collapsible
            :open="showArchived"
            :show-title="true"
            @toggle="showArchived = !showArchived"
            @open-entry="opened.openEntry"
            @menu="actions.openAt"
          />
        </div>
        <div v-else class="relative flex flex-1 items-center justify-center">
          <UiSkeleton v-if="artifacts.loading && total === 0" type="list-item-two-line" :count="4" class="w-full max-w-2xl" />
          <UiEmpty
            v-else-if="total === 0"
            :title="t('artifacts.emptyTitle')"
            text="Crie especificações, protótipos ou importe planos — ou peça para um agente gerar direto no Work."
          >
            <template #mascot>
              <VokiaMascot look="tudo-em-dia" />
            </template>
            <template #action>
              <div class="mt-2 grid w-full max-w-[540px] grid-cols-1 gap-2 sm:grid-cols-2">
                <button
                  type="button"
                  :disabled="!projects.selected"
                  class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover disabled:opacity-50"
                  @click="editor = {}"
                >
                  <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
                    <FileText class="size-3.5 text-muted group-hover:text-ink" />
                    <span>Novo documento</span>
                  </span>
                  <span class="text-tiny text-muted">Escreva uma especificação, RFC ou documentação.</span>
                </button>
                <button
                  type="button"
                  :disabled="!projects.selected"
                  class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover disabled:opacity-50"
                  @click="importing = true"
                >
                  <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
                    <Upload class="size-3.5 text-muted group-hover:text-ink" />
                    <span>Importar plano</span>
                  </span>
                  <span class="text-tiny text-muted">Traga um plano ou documento existente para o projeto.</span>
                </button>
                <button
                  type="button"
                  :disabled="!projects.selected"
                  class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover disabled:opacity-50"
                  @click="() => { if (projects.selected) { drafts.setText(composerDraftKey('conversation', projects.selected.id, feed.screen), t('artifacts.prototypeDraft')); navigation.openConversation() } }"
                >
                  <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
                    <LayoutTemplate class="size-3.5 text-muted group-hover:text-ink" />
                    <span>Gerar protótipo</span>
                  </span>
                  <span class="text-tiny text-muted">Peça para um agente montar frames interativos.</span>
                </button>
                <button
                  type="button"
                  class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover"
                  @click="navigation.openConversation()"
                >
                  <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
                    <MessageSquare class="size-3.5 text-muted group-hover:text-ink" />
                    <span>Pedir no Work</span>
                  </span>
                  <span class="text-tiny text-muted">Peça uma análise ou plano direto para um agente.</span>
                </button>
              </div>
            </template>
          </UiEmpty>
          <UiEmpty v-else :title="t('artifacts.nothingFound')">
            <template #action>
              <UiButton variant="quiet" size="sm" data-testid="artifacts-clear-filters" @press="browse.clearFilters">{{ t('artifacts.clearFilters') }}</UiButton>
            </template>
          </UiEmpty>
        </div>
      </div>
      </template>
    </div>

    <ArtifactEditorDialog v-if="editor" :document="editor.document" @close="editor = null" @saved="saved" />
    <PlanImportDialog v-if="importing" @close="importing = false" @done="imported" @done-document="importedDocument" />
    <ArtifactContextMenu
      v-if="actions.menu.value"
      :x="actions.menu.value.x"
      :y="actions.menu.value.y"
      :can-edit="isTextArtifact(actions.menu.value.entry.document)"
      :can-rename="Boolean(actions.menu.value.entry.document)"
      :archived="Boolean(actions.menu.value.entry.archivedAt)"
      @close="actions.close"
      @open="actions.open"
      @copy-mention="actions.copyMention"
      @rename="actions.rename"
      @edit="actions.edit"
      @export="actions.exportMarkdown"
      @archive="actions.toggleArchived"
      @delete="actions.remove"
    />
  </section>
</template>
