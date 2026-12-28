<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjects } from '../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import type { AttachmentBatch } from '../attachments/useComposerAttachments'
import { useBacklog } from '../backlog/useBacklog'
import { prototypeBarRoute, prototypeCardRequest } from './prototypeAgentRequest'
import { sendPrototypeRequest } from './prototypeThread'
import PrototypeCodeDrawer from './PrototypeCodeDrawer.vue'
import PrototypeComparePane from './PrototypeComparePane.vue'
import PrototypeContextMenu, { type PrototypeMenuItem } from './PrototypeContextMenu.vue'
import PrototypeHelp from './PrototypeHelp.vue'
import PrototypeHistoryPanel from './PrototypeHistoryPanel.vue'
import PrototypeHtmlFrame from './PrototypeHtmlFrame.vue'
import PrototypeInlineEditBox from './PrototypeInlineEditBox.vue'
import PrototypeLayersPanel, { type OutlineNode } from './PrototypeLayersPanel.vue'
import PrototypeStageOverlays from './PrototypeStageOverlays.vue'
import { autoLayoutFrames, CODE_DRAWER_WIDTH_REM, SIDE_PANEL_WIDTH_REM, STAGE_PADDING, stageBounds } from './prototypeLayout'
import { areaWithSources, withSource } from './prototypeElementSource'
import { prototypeThemeCss } from './prototypeHtmlBridge'
import { parsePrototypeBody } from './prototypeTypes'
import { useCanvasCamera, type FramePanGesture } from './useCanvasCamera'
import { useCanvasStatus } from './useCanvasStatus'
import { usePrototypeArea } from './usePrototypeArea'
import { usePrototypeAssignee } from './usePrototypeAssignee'
import { usePrototypeEditor, type DevicePreset, type PrototypePlacement } from './usePrototypeEditor'
import { usePrototypeFrameActions } from './usePrototypeFrameActions'
import { usePrototypeFrameDrag } from './usePrototypeFrameDrag'
import { usePrototypeFrameResize } from './usePrototypeFrameResize'
import { useAppPreferences } from '../settings/useAppPreferences'
import { usePrototypeOverlays } from './usePrototypeOverlays'
import { usePrototypeSelection } from './usePrototypeSelection'

const props = defineProps<{ document: ArtifactDocument; placement: PrototypePlacement }>()
const emit = defineEmits<{ updated: [doc: ArtifactDocument] }>()

const GOTO_FLASH_MS = 1400
const DOT_GRID_STYLE = 'background-image: radial-gradient(var(--color-dot) 1.2px, transparent 1.2px); background-size: 20px 20px;'

type FrameHandle = InstanceType<typeof PrototypeHtmlFrame>

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const drafts = useConversationDrafts()
const backlog = useBacklog()
const editor = usePrototypeEditor()
const prefs = useAppPreferences()

const documentRef = toRef(props, 'document')
const stageRef = ref<HTMLElement>()
const frameRefs = new Map<string, FrameHandle>()
const proto = computed(() => parsePrototypeBody(props.document.body, props.document.title))
const themeCss = computed(() => prototypeThemeCss(proto.value))
const codeFrameId = ref<string | null>(null)
const flashFrameId = ref<string | null>(null)
const dropping = ref(false)
let flashTimer: ReturnType<typeof setTimeout> | null = null

const camera = useCanvasCamera(stageRef)
const { showStatus, showError } = useCanvasStatus()
const { assignee, pick: pickAssignee } = usePrototypeAssignee(documentRef)
const selection = usePrototypeSelection(stageRef, camera.zoomScale)
const actions = usePrototypeFrameActions({ document: documentRef, proto, onUpdated: (doc) => emit('updated', doc), showStatus, showError })
const resize = usePrototypeFrameResize(proto, camera.zoomScale, (frameId, size) => actions.resizeFrame({ frameId, device: 'custom', ...size }))
const frames = computed(() => resize.resized.value.frames)
const drag = usePrototypeFrameDrag(resize.resized, camera.zoomScale, (frameId, position) => void actions.moveFrame(frameId, position))
const stageBox = computed(() => stageBounds(frames.value, drag.positions.value))
const overlays = usePrototypeOverlays({ stage: stageRef, zoom: camera.zoomScale, proto, documentId: computed(() => props.document.id) })
const area = usePrototypeArea({ stage: stageRef, zoom: camera.zoomScale, proto, frameRect: overlays.frameRect, onStart: selection.clear, onArea: selection.selectArea })
const framesBlocked = computed(() => camera.panning.value || area.fromBackground.value || drag.dragging.value !== null || resize.resizing.value !== null)
// Cada elemento vai ao agente com o trecho exato do código e as telas que repetem o componente.
const targets = computed(() => selection.elements.value.map((element) => withSource(proto.value, element)))
const areaTarget = computed(() => selection.area.value && areaWithSources(proto.value, selection.area.value))

const codeFrame = computed(() => proto.value.frames.find((frame) => frame.id === codeFrameId.value) ?? null)
const selectedFrame = computed(() => proto.value.frames.find((frame) => frame.id === selection.frameId.value) ?? proto.value.frames[0])

const menuItems = computed<PrototypeMenuItem[]>(() => [
  { id: 'edit', label: t('prototype.menuEdit') },
  ...(selection.commentAnchors.value.length > 0 ? [{ id: 'comment', label: t('prototype.menuComment') }] : []),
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

// Clique esquerdo no fundo do canvas desfaz a seleção (os frames param o clique antes de chegar aqui).
function onViewportClick(): void {
  if (!area.consumeClick()) selection.clear()
}

// O menu do botão direito não fica parado sobre uma tela que está andando.
function onFramePan(gesture: FramePanGesture): void {
  selection.closeMenu()
  camera.onFramePan(gesture)
}

// Interagir com o protótipo também desfaz a seleção, mas não descarta um pedido ou comentário em edição.
function onFramePress(): void {
  if (!selection.editMode.value) selection.clear()
}

function frameStyle(frameId: string): Record<string, string> {
  const position = drag.positions.value.get(frameId) ?? { x: 0, y: 0 }
  return { left: `${STAGE_PADDING + position.x}px`, top: `${STAGE_PADDING + position.y}px` }
}

function sendToAgent(prompt: string, attachments?: AttachmentBatch): void {
  const agentId = assignee.value
  const agentName = agentId ? roster.nameOf(agentId) : null
  const layer = selection.layerId.value
  const projectId = projects.selected?.id
  if (!layer || !agentId || !agentName || projectId === undefined) return
  const route = prototypeBarRoute(
    { documentId: props.document.id, title: props.document.title, assignee: agentId },
    null,
    prompt,
    targets.value,
    areaTarget.value,
  )
  if (!route) return
  selection.clear()
  feed.notify(t('prototype.sentToAssignee', { agent: agentName, layer }))
  void sendPrototypeRequest(
    {
      projectId,
      documentId: props.document.id,
      title: props.document.title,
      agent: route.to,
      itemId: props.document.itemId ?? null,
      originRoomId: props.document.originRoomId ?? null,
    },
    route.body,
    attachments,
  )
}

async function addComment(text: string): Promise<void> {
  const anchors = selection.commentAnchors.value
  selection.clear()
  for (const element of anchors) {
    await actions.changeComment({ action: 'add', frameId: element.frameId, selector: element.path || element.selector, text })
  }
}

function onSubmitEdit(text: string, attachments?: AttachmentBatch): void {
  if (selection.editMode.value === 'comment') void addComment(text)
  else sendToAgent(text, attachments)
}

// O card só cita o protótipo: quem implementa lê as telas pelo link, sem HTML copiado na descrição.
function createBacklogCard(): void {
  const screen = selection.frameId.value ? (selectedFrame.value?.title ?? null) : null
  backlog.startRequest(prototypeCardRequest(t, { documentId: props.document.id, documentTitle: props.document.title, screen }))
}

// Novo frame é um pedido ao agente: a ActionBar recebe o começo do pedido e a pessoa completa o que a tela deve ter.
function requestFrame(preset: DevicePreset): void {
  const key = composerDraftKey('bar', projects.selected?.id ?? null, feed.screen)
  drafts.prefill(key, t('prototype.request.newFrame', { device: preset.label, width: preset.width, height: preset.height }))
}

function fitView(): void {
  camera.fitView(stageBox.value)
}

async function autoArrange(): Promise<void> {
  const layout = autoLayoutFrames(proto.value.frames)
  const moved = await actions.arrangeFrames(layout)
  if (moved > 0) showStatus(t('prototype.autoArranged'))
  fitWhenLaidOut()
}

// Espera o layout do canvas assentar para medir a área visível.
function fitWhenLaidOut(): void {
  void nextTick(() => requestAnimationFrame(fitView))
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

let hoveredLayerFrameId: string | null = null

// Pré-seleciona no protótipo o elemento sob o mouse na lista de layers (mesmo contorno do hover direto).
function hoverLayer(target: { frameId: string; path: string } | null): void {
  if (hoveredLayerFrameId && hoveredLayerFrameId !== target?.frameId) frameRefs.get(hoveredLayerFrameId)?.hoverBySelector(null)
  hoveredLayerFrameId = target?.frameId ?? null
  if (target) frameRefs.get(target.frameId)?.hoverBySelector(target.path)
}

// Clicar numa layer equivale ao botão direito no elemento: centraliza na tela e abre o menu dele.
async function pickLayer(target: { frameId: string; path: string }): Promise<void> {
  const payload = await frameRefs.get(target.frameId)?.selectBySelector(target.path, true)
  if (!payload) return
  const viewport = stageRef.value?.parentElement?.getBoundingClientRect()
  if (!viewport) return selection.selectElement(payload)
  const { iframeRect, selection: picked } = payload
  const scale = camera.zoomScale.value
  const dx = viewport.left + viewport.width / 2 - (iframeRect.left + (picked.rect.left + picked.rect.width / 2) * scale)
  const dy = viewport.top + viewport.height / 2 - (iframeRect.top + (picked.rect.top + picked.rect.height / 2) * scale)
  camera.panBy(dx, dy)
  selection.selectElement({ ...payload, iframeRect: new DOMRect(iframeRect.left + dx, iframeRect.top + dy, iframeRect.width, iframeRect.height) })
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

const sidePanelRem = computed(() => {
  if (codeFrame.value) return CODE_DRAWER_WIDTH_REM
  return editor.panel === 'layers' || editor.panel === 'history' ? SIDE_PANEL_WIDTH_REM : 0
})
watch(sidePanelRem, (rem) => (editor.sidePanelRem = rem), { immediate: true })

const editorId = Symbol('prototype-canvas')
function attachEditor(): void {
  editor.attach(
    editorId,
    {
      requestFrame,
      createCard: createBacklogCard,
      fitView,
      autoArrange: () => void autoArrange(),
      closeEditBox: selection.clear,
      exportZip: () => void actions.exportZip(),
    },
    {
      placement: props.placement,
      documentId: props.document.id,
      title: props.document.title,
      itemId: props.document.itemId ?? null,
      originRoomId: props.document.originRoomId ?? null,
    },
  )
}
onMounted(() => {
  attachEditor()
  fitWhenLaidOut()
})
watch(
  () => [props.document.id, props.document.title, props.document.itemId, props.document.originRoomId],
  attachEditor,
)
watch(() => props.document.id, fitWhenLaidOut)
watch([assignee, () => editor.active], () => (editor.assignee = assignee.value), { immediate: true })
watch(targets, (elements) => (editor.selectedElements = elements), { immediate: true })
watch(areaTarget, (next) => (editor.selectedArea = next), { immediate: true })
onBeforeUnmount(() => {
  editor.detach(editorId)
  if (flashTimer !== null) clearTimeout(flashTimer)
})
</script>

<template>
  <div class="relative flex h-full min-h-0 flex-1 overflow-hidden">
    <div
      data-testid="prototype-canvas-view"
      class="relative flex h-full min-h-0 flex-1 overflow-hidden bg-paper select-none"
      :class="[camera.panning.value ? 'cursor-grabbing' : editor.tool === 'pan' ? 'cursor-grab' : editor.tool === 'select' ? 'cursor-crosshair' : '', dropping ? 'outline-2 -outline-offset-4 outline-accent outline-dashed' : '']"
      :style="DOT_GRID_STYLE"
      @contextmenu="selection.selectCanvas"
      @click="onViewportClick"
      @pointerdown.capture="camera.onPointerDown"
      @pointerdown="area.onPointerDown"
      @wheel="camera.onWheel"
      @dragover.prevent="dropping = true"
      @dragleave="dropping = false"
      @drop.prevent="onDrop"
    >
      <div
        ref="stageRef"
        class="relative flex min-w-max flex-col self-start"
        :style="{ transform: `translate(${camera.panX.value}px, ${camera.panY.value}px) scale(${camera.zoomScale.value})`, transformOrigin: '0 0' }"
      >
        <PrototypeComparePane v-if="editor.comparing" class="px-10 pt-10" :version="editor.comparing" @close="editor.comparing = null" />

        <div class="relative" :style="{ width: `${stageBox.x + stageBox.width}px`, height: `${stageBox.y + stageBox.height}px` }">
          <div
            v-for="frame in frames"
            :key="frame.id"
            class="absolute rounded-md transition-shadow duration-300"
            :class="[
              flashFrameId === frame.id ? 'ring-4 ring-accent/60 ring-offset-4 ring-offset-paper' : '',
              drag.dragging.value === frame.id ? 'z-10 shadow-paper' : '',
            ]"
            :style="frameStyle(frame.id)"
          >
            <PrototypeHtmlFrame
              :ref="(handle) => setFrameRef(frame.id, handle)"
              :frame="frame"
              :document-id="document.id"
              :animate="prefs.prototypeAssembleAnimation"
              :theme-css="themeCss"
              :assets="proto.assets"
              :components="proto.components"
              :tool="editor.tool"
              :highlighted="selection.frameIds.value.has(frame.id)"
              :dragging="framesBlocked"
              :zoom="camera.zoomScale.value"
              :resizing="resize.resizing.value === frame.id"
              :code-open="codeFrameId === frame.id"
              :can-delete="proto.frames.length > 1"
              @select="selection.selectElement"
              @press="onFramePress"
              @deselect="selection.deselect"
              @drag-start="drag.start(frame.id, $event)"
              @resize-start="(edge, event) => resize.start(frame.id, edge, event)"
              @pan="onFramePan"
              @area="area.onGesture"
              @zoom="camera.zoomAt($event.clientX, $event.clientY, $event.deltaY)"
              @goto="goToFrame"
              @resize="actions.resizeFrame"
              @toggle-code="toggleCodeDrawer"
              @copy-html="actions.copyFrameHtml"
              @duplicate="actions.duplicateFrame"
              @delete="removeFrame"
              @assembly="overlays.moveAssemblyCursor($event.frameId, $event.author, $event.rect)"
            />
          </div>
        </div>

        <PrototypeStageOverlays
          :cursors="overlays.cursors.value"
          :pins="overlays.pins.value"
          :assemblies="overlays.assemblies.value"
          :area="area.rect.value ?? selection.area.value?.stage ?? null"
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

    <PrototypeHelp />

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
      @hover="hoverLayer"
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
