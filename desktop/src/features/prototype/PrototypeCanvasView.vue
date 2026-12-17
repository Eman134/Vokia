<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { agentRequestMessage } from './prototypeAgentRequest'
import PrototypeCodeDrawer from './PrototypeCodeDrawer.vue'
import PrototypeComparePane from './PrototypeComparePane.vue'
import PrototypeContextMenu, { type PrototypeMenuItem } from './PrototypeContextMenu.vue'
import PrototypeHistoryPanel from './PrototypeHistoryPanel.vue'
import PrototypeHtmlFrame from './PrototypeHtmlFrame.vue'
import PrototypeInlineEditBox from './PrototypeInlineEditBox.vue'
import PrototypeLayersPanel, { type OutlineNode } from './PrototypeLayersPanel.vue'
import PrototypeStageOverlays from './PrototypeStageOverlays.vue'
import PrototypeTokensPopover from './PrototypeTokensPopover.vue'
import { parsePrototypeBody, type PrototypeTokens } from './prototypeTypes'
import { useCanvasCamera } from './useCanvasCamera'
import { useCanvasStatus } from './useCanvasStatus'
import { usePrototypeAssignee } from './usePrototypeAssignee'
import { usePrototypeEditor, type PrototypePlacement } from './usePrototypeEditor'
import { usePrototypeFrameActions } from './usePrototypeFrameActions'
import { usePrototypeOverlays } from './usePrototypeOverlays'
import { usePrototypeSelection } from './usePrototypeSelection'

const props = defineProps<{ document: ArtifactDocument; placement: PrototypePlacement }>()
const emit = defineEmits<{ updated: [doc: ArtifactDocument] }>()

const GOTO_FLASH_MS = 1400
const CARD_CODE_MAX_CHARS = 3000
const DOT_GRID_STYLE = 'background-image: radial-gradient(var(--color-dot) 1.2px, transparent 1.2px); background-size: 20px 20px;'

type FrameHandle = InstanceType<typeof PrototypeHtmlFrame>

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const drafts = useConversationDrafts()
const backlog = useBacklog()
const navigation = useNavigation()
const editor = usePrototypeEditor()

const documentRef = toRef(props, 'document')
const stageRef = ref<HTMLElement>()
const frameRefs = new Map<string, FrameHandle>()
const proto = computed(() => parsePrototypeBody(props.document.body, props.document.title))
const localTokens = ref<PrototypeTokens>({ ...proto.value.tokens })
const codeFrameId = ref<string | null>(null)
const flashFrameId = ref<string | null>(null)
const dropping = ref(false)
let flashTimer: ReturnType<typeof setTimeout> | null = null

const camera = useCanvasCamera()
const { status, showStatus, showError } = useCanvasStatus()
const { assignee, pick: pickAssignee } = usePrototypeAssignee(documentRef)
const selection = usePrototypeSelection(stageRef, camera.zoomScale)
const actions = usePrototypeFrameActions({ document: documentRef, proto, onUpdated: (doc) => emit('updated', doc), showStatus, showError })
const overlays = usePrototypeOverlays({ stage: stageRef, zoom: camera.zoomScale, proto, documentId: computed(() => props.document.id) })

const codeFrame = computed(() => proto.value.frames.find((frame) => frame.id === codeFrameId.value) ?? null)
const selectedFrame = computed(() => proto.value.frames.find((frame) => frame.id === selection.frameId.value) ?? proto.value.frames[0])

watch(() => proto.value.tokens, (tokens) => (localTokens.value = { ...tokens }), { deep: true })

const menuItems = computed<PrototypeMenuItem[]>(() => [
  { id: 'edit', label: t('prototype.menuEdit') },
  ...(selection.element.value ? [{ id: 'comment', label: t('prototype.menuComment') }] : []),
  { id: 'copyHtml', label: t('prototype.copyHtml') },
  { id: 'createCard', label: t('prototype.createCard') },
])

function setFrameRef(frameId: string, handle: unknown): void {
  if (handle) frameRefs.set(frameId, handle as FrameHandle)
  else frameRefs.delete(frameId)
}

function onMenuPick(id: string): void {
  if (id === 'edit') return selection.startEdit('agent')
  if (id === 'comment') return selection.startEdit('comment')
  if (id === 'copyHtml') void actions.copyFrameHtml(selection.frameId.value)
  else if (id === 'createCard') createBacklogCard()
  selection.clear()
}

function onViewportClick(): void {
  if (selection.editMode.value) selection.clear()
}

function sendToAgent(prompt: string): void {
  const agentName = assignee.value ? roster.nameOf(assignee.value) : null
  const layer = selection.layerId.value
  if (!layer || !agentName) return
  const text = agentRequestMessage(t, {
    agentName,
    documentId: props.document.id,
    documentTitle: props.document.title,
    frameId: selection.frameId.value,
    element: selection.element.value,
    prompt,
  })
  drafts.setText(composerDraftKey('conversation', projects.selected?.id ?? null, feed.screen), text)
  feed.notify(t('prototype.sentToAssignee', { agent: agentName, layer }))
  selection.clear()
  navigation.goTo('conversas')
}

async function addComment(text: string): Promise<void> {
  const element = selection.element.value
  if (!element) return
  selection.clear()
  await actions.changeComment({ action: 'add', frameId: element.frameId, selector: element.path || element.selector, text })
}

function onSubmitEdit(text: string): void {
  if (selection.editMode.value === 'comment') void addComment(text)
  else sendToAgent(text)
}

function createBacklogCard(): void {
  const frame = selectedFrame.value
  const layer = selection.layerId.value
  const target = layer ? `${frame?.title ?? ''} (${layer})`.trim() : (frame?.title ?? props.document.title)
  const code = selection.element.value?.outerHtml ?? frame?.html ?? ''
  backlog.startRequest({
    title: t('prototype.cardTitle', { target }),
    description: `[${props.document.title}](artifact://${props.document.id}) — ${target}${code ? `\n\n\`\`\`html\n${code.slice(0, CARD_CODE_MAX_CHARS)}\n\`\`\`` : ''}`,
  })
}

function goToFrame(target: string): void {
  const rect = overlays.frameRect(target)
  if (!rect) {
    showStatus(t('prototype.gotoMissing', { target }), true)
    return
  }
  camera.focusStagePoint(rect.x, rect.y)
  flashFrameId.value = target
  if (flashTimer !== null) clearTimeout(flashTimer)
  flashTimer = setTimeout(() => (flashFrameId.value = null), GOTO_FLASH_MS)
}

async function pickLayer(target: { frameId: string; path: string }): Promise<void> {
  const payload = await frameRefs.get(target.frameId)?.selectBySelector(target.path)
  if (payload) selection.selectElement(payload, false)
}

async function loadOutline(frameId: string): Promise<OutlineNode | null> {
  return (await frameRefs.get(frameId)?.loadOutline<OutlineNode>()) ?? null
}

function onDrop(event: DragEvent): void {
  dropping.value = false
  for (const file of Array.from(event.dataTransfer?.files ?? [])) void actions.uploadAsset(file)
}

function toggleCodeDrawer(frameId: string): void {
  codeFrameId.value = codeFrameId.value === frameId ? null : frameId
}

function removeFrame(frameId: string): void {
  if (codeFrameId.value === frameId) codeFrameId.value = null
  void actions.removeFrame(frameId)
}

const editorId = Symbol('prototype-canvas')
function attachEditor(): void {
  editor.attach(
    editorId,
    {
      addFrame: (preset) => void actions.addFrame(preset),
      copyHtml: () => void actions.copyFrameHtml(selection.frameId.value),
      createCard: createBacklogCard,
      resetCamera: camera.resetCamera,
      closeEditBox: selection.clear,
      exportHtml: () => void actions.exportHtml(),
    },
    { placement: props.placement, documentId: props.document.id },
  )
}
onMounted(attachEditor)
watch(() => props.document.id, attachEditor)
onBeforeUnmount(() => {
  editor.detach(editorId)
  if (flashTimer !== null) clearTimeout(flashTimer)
})
</script>

<template>
  <div class="relative flex h-full min-h-0 flex-1 overflow-hidden">
    <div
      data-testid="prototype-canvas-view"
      class="relative flex h-full min-h-0 flex-1 overflow-auto bg-paper select-none"
      :class="[editor.tool === 'pan' ? 'cursor-grab active:cursor-grabbing' : '', dropping ? 'outline-2 -outline-offset-4 outline-accent outline-dashed' : '']"
      :style="DOT_GRID_STYLE"
      @contextmenu="selection.selectCanvas"
      @click="onViewportClick"
      @pointerdown="camera.onPointerDown"
      @wheel="camera.onWheel"
      @dragover.prevent="dropping = true"
      @dragleave="dropping = false"
      @drop.prevent="onDrop"
    >
      <PrototypeTokensPopover
        v-if="editor.showSliders"
        v-model="localTokens"
        @save="actions.saveTokens(localTokens)"
        @close="editor.showSliders = false"
      />

      <div
        ref="stageRef"
        class="relative flex min-w-max flex-col gap-12 p-10 pb-36"
        :style="{ transform: `translate(${camera.panX.value}px, ${camera.panY.value}px) scale(${camera.zoomScale.value})`, transformOrigin: '0 0' }"
      >
        <PrototypeComparePane v-if="editor.comparing" :version="editor.comparing" @close="editor.comparing = null" />

        <div class="flex items-start gap-10">
          <div
            v-for="frame in proto.frames"
            :key="frame.id"
            class="rounded-md transition-shadow duration-300"
            :class="flashFrameId === frame.id ? 'ring-4 ring-accent/60 ring-offset-4 ring-offset-paper' : ''"
          >
            <PrototypeHtmlFrame
              :ref="(handle) => setFrameRef(frame.id, handle)"
              :frame="frame"
              :tokens="localTokens"
              :assets="proto.assets"
              :pan-mode="editor.tool === 'pan'"
              :highlighted="selection.frameId.value === frame.id && selection.element.value !== null"
              :code-open="codeFrameId === frame.id"
              :can-delete="proto.frames.length > 1"
              @select="selection.selectElement"
              @pan="camera.panBy($event.dx, $event.dy)"
              @goto="goToFrame"
              @resize="actions.resizeFrame"
              @toggle-code="toggleCodeDrawer"
              @copy-html="actions.copyFrameHtml"
              @duplicate="actions.duplicateFrame"
              @delete="removeFrame"
            />
          </div>
        </div>

        <PrototypeStageOverlays
          :cursors="overlays.cursors.value"
          :pins="overlays.pins.value"
          :links="overlays.links.value"
          @resolve="actions.changeComment({ action: 'resolve', commentId: $event })"
          @remove="actions.changeComment({ action: 'delete', commentId: $event })"
        />

        <PrototypeInlineEditBox
          v-if="selection.editMode.value && selection.layerId.value && selection.editBoxPos.value"
          :assignee="assignee"
          :mode="selection.editMode.value"
          :layer-id="selection.layerId.value"
          :x="selection.editBoxPos.value.x"
          :y="selection.editBoxPos.value.y"
          data-no-pan
          @update:assignee="pickAssignee"
          @submit="onSubmitEdit"
          @close="selection.clear"
        />
      </div>
    </div>

    <div
      v-if="status"
      role="status"
      data-testid="prototype-status"
      class="pointer-events-none absolute bottom-4 left-4 z-30 max-w-md rounded-md border bg-surface px-3 py-2 text-caption break-all shadow-paper"
      :class="status.error ? 'border-danger text-danger' : 'border-line text-ink'"
    >
      {{ status.text }}
    </div>

    <PrototypeContextMenu
      v-if="selection.menu.value"
      :x="selection.menu.value.x"
      :y="selection.menu.value.y"
      :items="menuItems"
      @pick="onMenuPick"
      @close="selection.closeMenu"
    />

    <PrototypeCodeDrawer v-if="codeFrame" :frame="codeFrame" :saving="actions.savingCode.value" @save="actions.saveCode(codeFrame.id, $event)" @close="codeFrameId = null" />
    <PrototypeLayersPanel
      v-else-if="editor.panel === 'layers'"
      :proto="proto"
      :active-frame-id="selection.frameId.value"
      :load-outline="loadOutline"
      @pick="pickLayer"
      @upload="actions.uploadAsset"
      @remove-asset="actions.removeAsset"
      @copied="showStatus(t('prototype.assetCopied', { ref: $event }))"
      @close="editor.panel = null"
    />
    <PrototypeHistoryPanel
      v-else-if="editor.panel === 'history'"
      :document="document"
      @updated="emit('updated', $event)"
      @status="showStatus"
      @close="editor.panel = null"
    />
  </div>
</template>
