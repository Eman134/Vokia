<script setup lang="ts">
import { Minus, MousePointer2, Play, Plus, SlidersHorizontal } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { agentName } from '../team/agents'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { deletePrototypeFrame, editPrototypeLayers, putPrototypeFrame } from './prototypeApi'
import type { HtmlElementSelection } from './prototypeHtmlBridge'
import PrototypeHtmlFrame from './PrototypeHtmlFrame.vue'
import PrototypeInlineEditBox from './PrototypeInlineEditBox.vue'
import PrototypeNodeView from './PrototypeNodeView.vue'
import {
  defaultHtmlTemplate,
  DEVICE_PRESETS,
  exportNodeToVueSnippet,
  parsePrototypeBody,
  type PrototypeDevice,
  type PrototypeFrame,
  type PrototypeTokens,
} from './prototypeTypes'

const props = defineProps<{
  document: ArtifactDocument
  zoom?: number
  showSliders?: boolean
}>()

const emit = defineEmits<{
  updated: [doc: ArtifactDocument]
  'update:showSliders': [value: boolean]
}>()

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const drafts = useConversationDrafts()
const backlog = useBacklog()
const navigation = useNavigation()

const stageRef = ref<HTMLElement>()
const tool = ref<'select' | 'interact' | 'pan'>('select')
const panX = ref(0)
const panY = ref(0)
const localZoom = ref(props.zoom ?? 0.85)
const selectedFrameId = ref<string | null>(null)
const selectedLayerId = ref<string | null>(null)
const selectedTag = ref<string>('div')
const selectedHtmlContext = ref<HtmlElementSelection | null>(null)
const editBoxPos = ref<{ x: number; y: number } | null>(null)
const localTokens = ref<PrototypeTokens>({ radius: 10, gap: 14, theme: 'light' })
const addMenuOpen = ref(false)

// Code drawer state
const codeFrameId = ref<string | null>(null)
const codeDraftTitle = ref('')
const codeDraftHtml = ref('')
const savingCode = ref(false)

const proto = computed(() => parsePrototypeBody(props.document.body))
const zoomScale = computed(() => Math.min(2, Math.max(0.25, localZoom.value)))
const codeFrame = computed(() => proto.value.frames.find((f) => f.id === codeFrameId.value) ?? null)

watch(
  () => props.zoom,
  (val) => {
    if (typeof val === 'number') localZoom.value = val
  },
)

watch(
  () => proto.value.tokens,
  (tokens) => {
    localTokens.value = { ...tokens }
  },
  { immediate: true, deep: true },
)

const defaultAssignee = computed(() => {
  if (props.document.author) return agentName(props.document.author)
  return roster.agents[0]?.name ?? 'Designer'
})

const assignees = computed(() => {
  const names = roster.agents.map((a) => a.name)
  if (!names.includes(defaultAssignee.value)) names.unshift(defaultAssignee.value)
  return names
})

function onSelectNode(payload: { frameId: string; layerId: string; tag: string; element: HTMLElement }): void {
  if (tool.value !== 'select') return
  selectedHtmlContext.value = null
  selectedFrameId.value = payload.frameId
  selectedLayerId.value = payload.layerId
  selectedTag.value = payload.tag
  const stage = stageRef.value
  if (stage) {
    const elRect = payload.element.getBoundingClientRect()
    const stageRect = stage.getBoundingClientRect()
    editBoxPos.value = {
      x: Math.max(20, (elRect.left - stageRect.left) / zoomScale.value),
      y: (elRect.bottom - stageRect.top) / zoomScale.value + 12,
    }
  }
}

function onSelectHtmlElement(payload: { selection: HtmlElementSelection; iframeRect: DOMRect }): void {
  if (tool.value !== 'select') return
  const { selection, iframeRect } = payload
  selectedHtmlContext.value = selection
  selectedFrameId.value = selection.frameId
  selectedLayerId.value = selection.selector || selection.tag
  selectedTag.value = selection.tag
  const stage = stageRef.value
  if (stage) {
    const stageRect = stage.getBoundingClientRect()
    const absLeft = iframeRect.left + selection.rect.left * zoomScale.value
    const absBottom = iframeRect.top + (selection.rect.top + selection.rect.height) * zoomScale.value
    editBoxPos.value = {
      x: Math.max(20, (absLeft - stageRect.left) / zoomScale.value),
      y: (absBottom - stageRect.top) / zoomScale.value + 12,
    }
  }
}

function closeEditBox(): void {
  selectedLayerId.value = null
  selectedHtmlContext.value = null
  editBoxPos.value = null
  addMenuOpen.value = false
}

function onViewportPointerDown(event: PointerEvent): void {
  if (tool.value !== 'pan' && event.button !== 1) return
  event.preventDefault()
  const startX = event.clientX - panX.value
  const startY = event.clientY - panY.value
  const onMove = (e: PointerEvent) => {
    panX.value = e.clientX - startX
    panY.value = e.clientY - startY
  }
  const onUp = () => {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function onViewportWheel(event: WheelEvent): void {
  if (!event.ctrlKey && !event.metaKey) return
  event.preventDefault()
  const delta = event.deltaY < 0 ? 0.1 : -0.1
  localZoom.value = Math.min(2, Math.max(0.25, Math.round((localZoom.value + delta) * 100) / 100))
}

function zoomBy(delta: number): void {
  localZoom.value = Math.min(2, Math.max(0.25, Math.round((localZoom.value + delta) * 100) / 100))
}

function resetCamera(): void {
  panX.value = 0
  panY.value = 0
  localZoom.value = 0.85
}

async function saveTokens(): Promise<void> {
  const projectId = projects.selected?.id
  const frameId = proto.value.frames[0]?.id
  if (!projectId || !frameId) return
  try {
    const updated = await editPrototypeLayers(
      projectId,
      props.document.id,
      frameId,
      [{ op: 'set_tokens', tokens: { ...localTokens.value } }],
      { author: 'user', label: 'Tokens' },
    )
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

async function addFrame(preset: (typeof DEVICE_PRESETS)[number]): Promise<void> {
  addMenuOpen.value = false
  const projectId = projects.selected?.id
  if (!projectId) return
  const index = proto.value.frames.length + 1
  const frameId = `frame-${Date.now().toString(36)}`
  const title = `${preset.label} ${index}`
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId,
      title,
      width: preset.width,
      height: preset.height,
      device: preset.id,
      html: defaultHtmlTemplate(title),
    })
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

async function resizeFrame(payload: { frameId: string; device: PrototypeDevice; width: number; height: number }): Promise<void> {
  const projectId = projects.selected?.id
  const frame = proto.value.frames.find((f) => f.id === payload.frameId)
  if (!projectId || !frame) return
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId: frame.id,
      title: frame.title,
      width: payload.width,
      height: payload.height,
      device: payload.device,
    })
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

async function duplicateFrame(frameId: string): Promise<void> {
  const projectId = projects.selected?.id
  const frame = proto.value.frames.find((f) => f.id === frameId)
  if (!projectId || !frame) return
  const newId = `frame-${Date.now().toString(36)}`
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId: newId,
      title: `${frame.title} (copy)`,
      width: frame.width,
      height: frame.height,
      device: frame.device,
      html: frame.html ?? defaultHtmlTemplate(`${frame.title} (copy)`),
    })
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

async function removeFrame(frameId: string): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || proto.value.frames.length <= 1) return
  if (codeFrameId.value === frameId) codeFrameId.value = null
  try {
    const updated = await deletePrototypeFrame(projectId, props.document.id, frameId)
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

function toggleCodeDrawer(frameId: string): void {
  if (codeFrameId.value === frameId) {
    codeFrameId.value = null
    return
  }
  const frame = proto.value.frames.find((f) => f.id === frameId)
  if (!frame) return
  codeFrameId.value = frame.id
  codeDraftTitle.value = frame.title
  codeDraftHtml.value = frame.html ?? defaultHtmlTemplate(frame.title)
}

async function saveCodeDrawer(): Promise<void> {
  const projectId = projects.selected?.id
  const frame = codeFrame.value
  if (!projectId || !frame || savingCode.value) return
  savingCode.value = true
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId: frame.id,
      title: codeDraftTitle.value.trim() || frame.title,
      width: frame.width,
      height: frame.height,
      device: frame.device,
      html: codeDraftHtml.value,
    })
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  } finally {
    savingCode.value = false
  }
}

function onSubmitInlineEdit(payload: { assignee: string; prompt: string }): void {
  if (!selectedFrameId.value || !selectedLayerId.value) return
  const htmlCtx = selectedHtmlContext.value
  const text = htmlCtx
    ? `@${payload.assignee} no protótipo [${props.document.title}](artifact://${props.document.id}) (frame \`${selectedFrameId.value}\`, elemento \`${htmlCtx.selector}\` <${htmlCtx.tag}>${htmlCtx.text ? ` "${htmlCtx.text}"` : ''}): ${payload.prompt}\n\nAtualize o HTML completo do frame usando \`prototype_put_frame\` (parâmetro \`html\`).`
    : `@${payload.assignee} no protótipo [${props.document.title}](artifact://${props.document.id}) (frame \`${selectedFrameId.value}\`, camada \`#${selectedLayerId.value}\`): ${payload.prompt}`
  const key = composerDraftKey('conversation', projects.selected?.id ?? null, feed.screen)
  drafts.setText(key, text)
  feed.notify(t('prototype.sentToAssignee', { agent: payload.assignee, layer: selectedLayerId.value }))
  closeEditBox()
  navigation.goTo('conversas')
}

async function copyFrameHtml(frameId?: string): Promise<void> {
  const frame: PrototypeFrame | undefined =
    (frameId ? proto.value.frames.find((f) => f.id === frameId) : undefined) ??
    proto.value.frames.find((f) => f.id === selectedFrameId.value) ??
    proto.value.frames[0]
  if (!frame) return
  const code =
    frame.html ??
    (frame.rootIds[0] ? exportNodeToVueSnippet(frame, selectedLayerId.value ?? frame.rootIds[0]) : '')
  if (!code) return
  try {
    await navigator.clipboard.writeText(code)
    feed.notify(t('prototype.copiedHtml', { title: frame.title }))
  } catch {
    feed.notify(t('prototype.copyFailed'))
  }
}

function createBacklogCard(): void {
  const frame = proto.value.frames.find((f) => f.id === selectedFrameId.value) ?? proto.value.frames[0]
  const target = selectedLayerId.value ? `${frame?.title ?? ''} (${selectedLayerId.value})`.trim() : frame?.title ?? props.document.title
  const code =
    selectedHtmlContext.value?.outerHtml ??
    frame?.html ??
    (frame && selectedLayerId.value ? exportNodeToVueSnippet(frame, selectedLayerId.value) : '')
  backlog.startRequest({
    title: t('prototype.cardTitle', { target }),
    description: `[${props.document.title}](artifact://${props.document.id}) — ${target}${code ? `\n\n\`\`\`html\n${code.slice(0, 3000)}\n\`\`\`` : ''}`,
  })
}
</script>

<template>
  <div class="relative flex h-full min-h-0 flex-1 overflow-hidden">
    <div
      data-testid="prototype-canvas-view"
      class="relative flex h-full min-h-0 flex-1 overflow-auto bg-paper select-none"
      :class="tool === 'pan' ? 'cursor-grab active:cursor-grabbing' : ''"
      style="background-image: radial-gradient(var(--color-dot) 1.2px, transparent 1.2px); background-size: 20px 20px;"
      @click="closeEditBox"
      @pointerdown="onViewportPointerDown"
      @wheel="onViewportWheel"
    >
      <!-- Sliders de tokens -->
      <div
        v-if="showSliders"
        data-testid="prototype-sliders-popover"
        class="absolute top-3 right-3 z-20 flex w-56 flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-bar"
        @click.stop
        @pointerdown.stop
      >
        <div class="flex items-center justify-between">
          <span class="text-caption font-semibold text-ink">{{ t('prototype.slidersTitle') }}</span>
          <button
            type="button"
            :aria-label="t('common.close')"
            :title="t('common.close')"
            class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
            :class="INK_FOCUS_CLASSES"
            @click="emit('update:showSliders', false)"
          >
            ×
          </button>
        </div>
        <label class="flex flex-col gap-1 text-[11.5px] text-muted">
          <span class="flex justify-between"><span>{{ t('prototype.tokenRadius') }}</span><strong class="font-mono text-ink">{{ localTokens.radius }}px</strong></span>
          <input v-model.number="localTokens.radius" type="range" min="0" max="24" class="w-full cursor-pointer accent-accent" @change="saveTokens" />
        </label>
        <label class="flex flex-col gap-1 text-[11.5px] text-muted">
          <span class="flex justify-between"><span>{{ t('prototype.tokenGap') }}</span><strong class="font-mono text-ink">{{ localTokens.gap }}px</strong></span>
          <input v-model.number="localTokens.gap" type="range" min="6" max="26" class="w-full cursor-pointer accent-accent" @change="saveTokens" />
        </label>
        <div class="grid grid-cols-2 gap-1 rounded-md border border-line bg-surface-2 p-0.5">
          <button
            type="button"
            class="h-6 cursor-pointer rounded-sm text-tiny font-medium"
            :class="localTokens.theme === 'light' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted'"
            @click="localTokens.theme = 'light'; void saveTokens()"
          >
            {{ t('prototype.themeLight') }}
          </button>
          <button
            type="button"
            class="h-6 cursor-pointer rounded-sm text-tiny font-medium"
            :class="localTokens.theme === 'dark' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted'"
            @click="localTokens.theme = 'dark'; void saveTokens()"
          >
            {{ t('prototype.themeDark') }}
          </button>
        </div>
      </div>

      <!-- Palco infinito com múltiplos frames HTML (e fallback legado de nós) -->
      <div
        ref="stageRef"
        class="relative flex min-w-max items-start gap-10 p-10 pb-36"
        :style="{ transform: `translate(${panX}px, ${panY}px) scale(${zoomScale})`, transformOrigin: '0 0' }"
      >
        <template v-for="frame in proto.frames" :key="frame.id">
          <PrototypeHtmlFrame
            v-if="frame.html !== undefined"
            :frame="frame"
            :tokens="localTokens"
            :inspect-mode="tool === 'select'"
            :code-open="codeFrameId === frame.id"
            :can-delete="proto.frames.length > 1"
            @select="onSelectHtmlElement"
            @resize="resizeFrame"
            @toggle-code="toggleCodeDrawer"
            @copy-html="copyFrameHtml"
            @duplicate="duplicateFrame"
            @delete="removeFrame"
          />

          <div v-else class="flex flex-col gap-2">
            <div class="flex items-center justify-between px-0.5 text-[11.5px] font-medium text-muted">
              <span>{{ frame.title }}</span>
              <span class="font-mono text-[10.5px] text-faint">{{ frame.width }} × {{ frame.height }}</span>
            </div>
            <div
              data-proto-frame
              class="flex flex-col rounded-md border border-line p-5 shadow-bar"
              :style="{
                width: `${frame.width}px`,
                minHeight: `${frame.height}px`,
                gap: `${localTokens.gap}px`,
                '--p-radius': `${localTokens.radius}px`,
                '--p-bg': localTokens.theme === 'dark' ? '#18181b' : '#ffffff',
                '--p-surface': localTokens.theme === 'dark' ? '#232328' : '#f8f7f4',
                '--p-ink': localTokens.theme === 'dark' ? '#f4f4f5' : '#18181b',
                '--p-muted': localTokens.theme === 'dark' ? '#a1a1aa' : '#64646f',
                '--p-line': localTokens.theme === 'dark' ? '#32323a' : '#e4e2dc',
                '--p-accent': localTokens.theme === 'dark' ? '#f58a5b' : '#c94a1d',
                background: 'var(--p-bg)',
                color: 'var(--p-ink)',
              }"
            >
              <PrototypeNodeView
                v-for="rootId in frame.rootIds"
                :key="rootId"
                :frame="frame"
                :node-id="rootId"
                :selected-layer-id="selectedLayerId"
                :selected-frame-id="selectedFrameId"
                @select="onSelectNode"
              />
            </div>
          </div>
        </template>

        <PrototypeInlineEditBox
          v-if="selectedLayerId && editBoxPos"
          :layer-id="selectedLayerId"
          :tag="selectedTag"
          :x="editBoxPos.x"
          :y="editBoxPos.y"
          :default-assignee="defaultAssignee"
          :assignees="assignees"
          @submit="onSubmitInlineEdit"
          @close="closeEditBox"
        />
      </div>

      <!-- Toolbar flutuante estilo Claude Design -->
      <div
        class="fixed bottom-4 left-1/2 z-15 flex -translate-x-1/2 items-center gap-1 rounded-md border border-line bg-surface px-1.5 py-1 shadow-bar"
        style="position: sticky; margin: auto auto 14px;"
        @click.stop
        @pointerdown.stop
      >
        <button
          type="button"
          class="grid size-7 cursor-pointer place-items-center rounded-sm transition-colors"
          :class="[tool === 'select' ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
          :title="t('prototype.toolSelect')"
          :aria-label="t('prototype.toolSelect')"
          :aria-pressed="tool === 'select'"
          @click="tool = 'select'"
        >
          <UiIcon :icon="MousePointer2" :size="14" />
        </button>
        <button
          type="button"
          class="grid size-7 cursor-pointer place-items-center rounded-sm transition-colors"
          :class="[tool === 'interact' ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
          :title="t('prototype.toolInteract')"
          :aria-label="t('prototype.toolInteract')"
          :aria-pressed="tool === 'interact'"
          data-testid="prototype-tool-interact"
          @click="tool = 'interact'; closeEditBox()"
        >
          <UiIcon :icon="Play" :size="13.5" />
        </button>
        <button
          type="button"
          class="grid size-7 cursor-pointer place-items-center rounded-sm transition-colors"
          :class="[tool === 'pan' ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
          :title="t('prototype.toolPan')"
          :aria-label="t('prototype.toolPan')"
          :aria-pressed="tool === 'pan'"
          @click="tool = 'pan'; closeEditBox()"
        >
          <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 11V6a2 2 0 0 0-4 0v4M14 10V4a2 2 0 0 0-4 0v6M10 10.5V6a2 2 0 0 0-4 0v8l-2-2a2 2 0 0 0-2.8 2.8L7 21h9a6 6 0 0 0 6-6v-5a2 2 0 1 0-4 0" /></svg>
        </button>

        <div class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />

        <button
          type="button"
          class="grid size-6.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :title="t('prototype.zoomOut')"
          :aria-label="t('prototype.zoomOut')"
          @click="zoomBy(-0.15)"
        >
          <UiIcon :icon="Minus" :size="13" />
        </button>
        <button
          type="button"
          class="h-6.5 min-w-11 cursor-pointer rounded-sm px-1 font-mono text-[11px] text-muted tabular-nums hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :title="t('prototype.resetCamera')"
          @click="resetCamera"
        >
          {{ Math.round(zoomScale * 100) }}%
        </button>
        <button
          type="button"
          class="grid size-6.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :title="t('prototype.zoomIn')"
          :aria-label="t('prototype.zoomIn')"
          @click="zoomBy(0.15)"
        >
          <UiIcon :icon="Plus" :size="13" />
        </button>

        <div class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />

        <div class="relative">
          <button
            type="button"
            class="inline-flex h-6.5 cursor-pointer items-center gap-1 rounded-sm px-2 text-[11.5px] font-medium text-ink hover:bg-hover"
            :class="INK_FOCUS_CLASSES"
            data-testid="prototype-add-frame"
            @click="addMenuOpen = !addMenuOpen"
          >
            <UiIcon :icon="Plus" :size="13" />
            <span>{{ t('prototype.addFrame') }}</span>
          </button>
          <div
            v-if="addMenuOpen"
            class="absolute bottom-full left-0 z-30 mb-2 flex w-44 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
          >
            <button
              v-for="preset in DEVICE_PRESETS"
              :key="preset.id"
              type="button"
              class="flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-caption text-ink hover:bg-hover"
              @click="addFrame(preset)"
            >
              <span>{{ preset.label }}</span>
              <span class="font-mono text-tiny text-muted">{{ preset.width }}×{{ preset.height }}</span>
            </button>
          </div>
        </div>

        <button
          type="button"
          class="grid size-7 cursor-pointer place-items-center rounded-sm transition-colors"
          :class="[showSliders ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
          :title="t('prototype.slidersTitle')"
          :aria-label="t('prototype.slidersTitle')"
          @click="emit('update:showSliders', !showSliders)"
        >
          <UiIcon :icon="SlidersHorizontal" :size="13.5" />
        </button>

        <div class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />

        <button
          type="button"
          class="h-6.5 cursor-pointer rounded-sm px-2 text-[11.5px] font-medium text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          @click="copyFrameHtml()"
        >
          {{ t('prototype.copyHtml') }}
        </button>
        <button
          type="button"
          class="h-6.5 cursor-pointer rounded-sm px-2 text-[11.5px] font-medium text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          @click="createBacklogCard"
        >
          {{ t('prototype.createCard') }}
        </button>
      </div>
    </div>

    <!-- Drawer lateral de edição HTML/CSS/JS ao vivo -->
    <aside
      v-if="codeFrame"
      class="flex w-96 shrink-0 flex-col border-l border-line bg-surface"
      data-testid="prototype-code-drawer"
    >
      <div class="flex items-center justify-between gap-2 border-b border-line px-3 py-2">
        <span class="text-caption font-semibold text-ink">{{ t('prototype.codeDrawerTitle') }}</span>
        <div class="flex items-center gap-1.5">
          <UiButton variant="primary" size="sm" :disabled="savingCode" data-testid="prototype-save-code" @press="saveCodeDrawer">
            {{ t('prototype.saveCode') }}
          </UiButton>
          <button
            type="button"
            class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
            :aria-label="t('common.close')"
            @click="codeFrameId = null"
          >
            ×
          </button>
        </div>
      </div>
      <div class="border-b border-line px-3 py-2">
        <label class="flex flex-col gap-1 text-tiny text-muted">
          <span>{{ t('prototype.frameTitleLabel') }}</span>
          <input
            v-model="codeDraftTitle"
            type="text"
            class="rounded-sm border border-line bg-surface-2 px-2 py-1 text-caption text-ink outline-none focus:border-accent"
          />
        </label>
      </div>
      <textarea
        v-model="codeDraftHtml"
        spellcheck="false"
        class="min-h-0 flex-1 resize-none bg-surface-2 p-3 font-mono text-[12px] leading-relaxed text-ink outline-none"
      />
    </aside>
  </div>
</template>
