<script setup lang="ts">
import { CircleAlert, Code2, Copy, Files, Trash2 } from 'lucide-vue-next'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { requestFrame } from './frameChannel'
import { assembleDelays, type AssemblePiece } from './prototypeAssemble'
import { buildPrototypeSrcdoc, expandPrototypeComponents, inlineAssets, scriptsOf, type FrameSelectEvent, type HtmlElementSelection } from './prototypeHtmlBridge'
import { registerPrototypeFrame } from './prototypeFrameUrl'
import { DEVICE_PRESETS, type PrototypeDevice, type PrototypeFrame } from './prototypeTypes'
import type { PrototypeTool } from './usePrototypeEditor'
import PrototypeResizeHandles from './PrototypeResizeHandles.vue'
import type { FramePanGesture } from './useCanvasCamera'
import type { AreaGesture } from './usePrototypeArea'
import { usePrototypeLive } from './usePrototypeLive'
import type { ResizeEdge } from './usePrototypeFrameResize'

interface ScrollPosition {
  x: number
  y: number
}

const props = defineProps<{
  frame: PrototypeFrame
  documentId: string
  animate: boolean
  themeCss: string
  assets: Record<string, string>
  components?: Record<string, string>
  tool: PrototypeTool
  highlighted: boolean
  zoom: number
  resizing: boolean
  dragging: boolean
  codeOpen: boolean
  canDelete: boolean
}>()

const emit = defineEmits<{
  select: [payload: FrameSelectEvent]
  deselect: [payload: { frameId: string; path: string }]
  press: []
  dragStart: [event: PointerEvent]
  resizeStart: [edge: ResizeEdge, event: PointerEvent]
  pan: [gesture: FramePanGesture]
  area: [gesture: AreaGesture]
  zoom: [payload: { clientX: number; clientY: number; deltaY: number }]
  goto: [target: string]
  resize: [payload: { frameId: string; device: PrototypeDevice; width: number; height: number }]
  toggleCode: [frameId: string]
  copyHtml: [frameId: string]
  duplicate: [frameId: string]
  delete: [frameId: string]
  assembly: [payload: { frameId: string; author: string | null; rect: { left: number; top: number; width: number; height: number } | null }]
}>()

const FREE_SIZE = 'free'

const { t } = useI18n()
// Tamanho arrastado não é o do dispositivo: o seletor mostra as medidas reais até alguém escolher um dispositivo.
const sizeOption = computed(() => {
  const { device, width, height } = props.frame
  return DEVICE_PRESETS.find((item) => item.id === device && item.width === width && item.height === height)?.id ?? FREE_SIZE
})
const iframeRef = ref<HTMLIFrameElement>()
const runtimeErrors = ref<string[]>([])
const assembling = ref(false)
const live = usePrototypeLive()
let assemblyRun = 0
let scrollToRestore: ScrollPosition | null = null

const html = computed(() => inlineAssets(expandPrototypeComponents(props.frame.html ?? '', props.components), props.assets))
const frameUrl = ref<string>()
let hasScripts = scriptsOf(html.value) !== ''
let loadRun = 0

async function loadFrameUrl(next: string): Promise<void> {
  const run = ++loadRun
  const url = await registerPrototypeFrame(buildPrototypeSrcdoc(props.frame.id, next, props.themeCss))
  if (run === loadRun) frameUrl.value = url
}

// Revisão nova entra no DOM vivo (sem piscar nem perder estado). Com script, o frame recarrega: o diff apagaria o que
// o script desenhou e deixaria os elementos novos sem os ouvintes dele.
// Revisão de agente entra montada peça a peça quando a animação está ligada.
watch(html, async (next) => {
  const hadScripts = hasScripts
  hasScripts = scriptsOf(next) !== ''
  assemblyRun += 1
  assembling.value = false
  if (hadScripts || hasScripts) return reload(next)
  const staged = props.animate && !prefersReducedMotion() && live.takeAssembly(props.documentId, props.frame.id)
  const applied = await requestFrame<true | { pieces: AssemblePiece[] }>(iframeRef.value, 'html', {
    html: next,
    assemble: Boolean(staged),
    diffOnly: true,
  })
  if (!applied) return reload(next)
  if (typeof applied === 'object' && staged && applied.pieces.length > 0) {
    void playAssembly(applied.pieces, staged.author)
  }
})

async function reload(next: string): Promise<void> {
  const run = assemblyRun
  const scroll = await requestFrame<ScrollPosition>(iframeRef.value, 'scroll')
  if (run !== assemblyRun) return
  scrollToRestore = scroll
  runtimeErrors.value = []
  await loadFrameUrl(next)
}

function onFrameLoad(): void {
  postMode()
  if (scrollToRestore) void requestFrame(iframeRef.value, 'scroll', { to: scrollToRestore })
  scrollToRestore = null
}

function prefersReducedMotion(): boolean {
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches
}

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms))
const ASSEMBLY_SETTLE_MS = 700

async function playAssembly(pieces: AssemblePiece[], author: string | null): Promise<void> {
  const run = ++assemblyRun
  assembling.value = true
  const delays = assembleDelays(pieces)
  for (let index = 0; index < pieces.length; index += 1) {
    await sleep(delays[index]!)
    if (run !== assemblyRun) return
    const revealed = await requestFrame<{ rect: { left: number; top: number; width: number; height: number } | null }>(iframeRef.value, 'reveal', { index })
    if (run !== assemblyRun) return
    emit('assembly', { frameId: props.frame.id, author, rect: revealed?.rect ?? null })
  }
  await sleep(ASSEMBLY_SETTLE_MS)
  if (run === assemblyRun) await finishAssembly()
}

async function finishAssembly(): Promise<void> {
  assemblyRun += 1
  assembling.value = false
  emit('assembly', { frameId: props.frame.id, author: null, rect: null })
  await requestFrame(iframeRef.value, 'assemble-end')
}

function onWindowKeydown(event: KeyboardEvent): void {
  if (assembling.value && event.key === 'Escape') void finishAssembly()
}

function postMode(): void {
  iframeRef.value?.contentWindow?.postMessage({ type: 'vokia-proto-mode', tool: props.tool }, '*')
}

watch(() => props.tool, postMode)
watch(
  () => props.highlighted,
  (on) => {
    if (!on) iframeRef.value?.contentWindow?.postMessage({ type: 'vokia-proto-clear-selection' }, '*')
  },
)
watch(
  () => props.themeCss,
  (css) => iframeRef.value?.contentWindow?.postMessage({ type: 'vokia-proto-tokens', css }, '*'),
)

function selectionOf(data: Record<string, unknown>): HtmlElementSelection {
  return {
    frameId: props.frame.id,
    selector: String(data.selector ?? ''),
    path: String(data.path ?? ''),
    tag: String(data.tag ?? 'div'),
    text: String(data.text ?? ''),
    outerHtml: String(data.outerHtml ?? ''),
    rect: (data.rect as HtmlElementSelection['rect']) ?? { left: 0, top: 0, width: 0, height: 0 },
    pointer: (data.pointer as HtmlElementSelection['pointer']) ?? { x: 0, y: 0 },
  }
}

function payloadOf(data: Record<string, unknown>): FrameSelectEvent | null {
  const iframe = iframeRef.value
  if (!iframe) return null
  return { selection: selectionOf(data), iframeRect: iframe.getBoundingClientRect(), additive: data.additive === true, menu: data.menu === true, keep: data.keep === true }
}

function emitSelection(data: Record<string, unknown>): void {
  const payload = payloadOf(data)
  if (payload) emit('select', payload)
}

async function startPendingAssemblyOnReady(): Promise<void> {
  if (!props.animate || prefersReducedMotion()) return
  const staged = live.takeAssembly(props.documentId, props.frame.id)
  if (!staged) return
  const applied = await requestFrame<true | { pieces: AssemblePiece[] }>(iframeRef.value, 'html', {
    assemble: true,
    diffOnly: false,
  })
  if (applied && typeof applied === 'object') {
    void playAssembly(applied.pieces, staged.author)
  }
}

function onMessage(event: MessageEvent): void {
  const data = event.data as Record<string, unknown> | null
  if (!data || typeof data !== 'object' || event.source !== iframeRef.value?.contentWindow) return
  if (data.type === 'vokia-proto-ready') {
    postMode()
    void startPendingAssemblyOnReady()
  }
  else if (data.type === 'vokia-proto-pan') emitPan(data)
  else if (data.type === 'vokia-proto-zoom') emitZoom(data)
  else if (data.type === 'vokia-proto-area') emitArea(data)
  else if (data.type === 'vokia-proto-select') emitSelection(data)
  else if (data.type === 'vokia-proto-press') emit('press')
  else if (data.type === 'vokia-proto-deselect') emit('deselect', { frameId: props.frame.id, path: String(data.path ?? '') })
  else if (data.type === 'vokia-proto-goto' && typeof data.target === 'string') emit('goto', data.target)
  else if (data.type === 'vokia-proto-runtime') runtimeErrors.value = [...runtimeErrors.value, String(data.message ?? '')]
}

// O frame informa o ponteiro em coordenadas do iframe, que estão em escala 1: o retângulo dele diz o zoom atual.
function clientPoint(data: Record<string, unknown>): { clientX: number; clientY: number } | null {
  const iframe = iframeRef.value
  if (!iframe) return null
  const rect = iframe.getBoundingClientRect()
  const scale = iframe.clientWidth > 0 ? rect.width / iframe.clientWidth : 1
  return { clientX: rect.left + Number(data.x) * scale, clientY: rect.top + Number(data.y) * scale }
}

function emitZoom(data: Record<string, unknown>): void {
  const point = clientPoint(data)
  if (point) emit('zoom', { ...point, deltaY: Number(data.deltaY) || 0 })
}

function emitPan(data: Record<string, unknown>): void {
  if (data.phase === 'end') return emit('pan', { phase: 'end' })
  if (data.phase === 'start') {
    const point = clientPoint(data)
    if (point) emit('pan', { phase: 'start', button: Number(data.button), ...point })
    return
  }
  const ratio = Number(data.screenRatio)
  const scale = Math.abs(ratio - 1) < Math.abs(ratio - props.zoom) ? props.zoom : 1
  emit('pan', { phase: 'move', dx: Number(data.dx) * scale, dy: Number(data.dy) * scale })
}

function emitArea(data: Record<string, unknown>): void {
  const point = clientPoint(data)
  if (point) emit('area', { ...point, phase: data.phase as AreaGesture['phase'] })
}

function onDeviceChange(event: Event): void {
  const value = (event.target as HTMLSelectElement).value as PrototypeDevice
  const preset = DEVICE_PRESETS.find((item) => item.id === value)
  if (!preset) return
  emit('resize', { frameId: props.frame.id, device: preset.id, width: preset.width, height: preset.height })
}

// A linha de título é a alça de arrasto do frame; os controles dela continuam clicáveis.
function onHeaderPointerDown(event: PointerEvent): void {
  if ((event.target as HTMLElement).closest('button, select, input')) return
  emit('dragStart', event)
}

async function selectBySelector(selector: string, focus = false): Promise<FrameSelectEvent | null> {
  const data = await requestFrame<Record<string, unknown>>(iframeRef.value, 'select', { selector, focus })
  return data ? payloadOf(data) : null
}

function hoverBySelector(selector: string | null): void {
  iframeRef.value?.contentWindow?.postMessage({ type: 'vokia-proto-hover', selector: selector ?? '' }, '*')
}

const loadOutline = <T,>() => requestFrame<T>(iframeRef.value, 'outline')

onMounted(() => {
  window.addEventListener('message', onMessage)
  window.addEventListener('keydown', onWindowKeydown)
  void loadFrameUrl(html.value)
})
onUnmounted(() => {
  loadRun += 1
  assemblyRun += 1
  emit('assembly', { frameId: props.frame.id, author: null, rect: null })
  window.removeEventListener('message', onMessage)
  window.removeEventListener('keydown', onWindowKeydown)
})

defineExpose({ selectBySelector, hoverBySelector, loadOutline })
</script>

<template>
  <div class="flex flex-col gap-2" data-testid="prototype-html-frame" :data-frame-id="frame.id" @click.stop>
    <div
      data-no-pan
      data-testid="prototype-frame-handle"
      class="flex cursor-grab items-center justify-between gap-2 px-0.5 text-meta font-medium text-muted active:cursor-grabbing"
      @pointerdown="onHeaderPointerDown"
    >
      <div class="flex min-w-0 items-center gap-2">
        <span class="truncate font-semibold text-ink">{{ frame.title }}</span>
        <span
          v-if="runtimeErrors.length"
          class="inline-flex items-center gap-1 rounded-sm bg-danger/10 px-1.5 py-0.5 font-mono text-micro text-danger"
          :title="runtimeErrors.join('\n')"
          data-testid="prototype-frame-errors"
        >
          <UiIcon :icon="CircleAlert" :size="11" />
          {{ runtimeErrors.length }}
        </span>
        <select
          :value="sizeOption"
          class="cursor-pointer rounded-sm border border-line bg-surface px-1.5 py-0.5 font-mono text-micro text-muted outline-none hover:text-ink"
          :aria-label="frame.title"
          @change="onDeviceChange"
        >
          <option v-if="sizeOption === FREE_SIZE" :value="FREE_SIZE">{{ t('prototype.freeSize') }} ({{ frame.width }}×{{ frame.height }})</option>
          <option v-for="preset in DEVICE_PRESETS" :key="preset.id" :value="preset.id">
            {{ preset.label }} ({{ preset.width }}×{{ preset.height }})
          </option>
        </select>
      </div>
      <div class="flex shrink-0 items-center gap-0.5">
        <button
          type="button"
          class="inline-flex h-6 cursor-pointer items-center gap-1 rounded-sm px-1.5 text-tiny transition-colors"
          :class="[codeOpen ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
          :title="t('prototype.editCode')"
          data-testid="prototype-frame-code"
          @click="emit('toggleCode', frame.id)"
        >
          <UiIcon :icon="Code2" :size="13" />
          <span>HTML</span>
        </button>
        <button
          type="button"
          class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :title="t('prototype.copyHtml')"
          :aria-label="t('prototype.copyHtml')"
          @click="emit('copyHtml', frame.id)"
        >
          <UiIcon :icon="Copy" :size="12.5" />
        </button>
        <button
          type="button"
          class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :title="t('prototype.duplicateFrame')"
          :aria-label="t('prototype.duplicateFrame')"
          @click="emit('duplicate', frame.id)"
        >
          <UiIcon :icon="Files" :size="12.5" />
        </button>
        <button
          v-if="canDelete"
          type="button"
          class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-danger"
          :class="INK_FOCUS_CLASSES"
          :title="t('common.delete')"
          :aria-label="t('common.delete')"
          @click="emit('delete', frame.id)"
        >
          <UiIcon :icon="Trash2" :size="12.5" />
        </button>
      </div>
    </div>

    <div class="relative" :style="{ width: `${frame.width}px`, height: `${frame.height}px` }">
      <div data-proto-frame class="relative size-full overflow-hidden rounded-md border border-line bg-surface shadow-bar">
        <iframe
          v-if="frameUrl"
          ref="iframeRef"
          :title="frame.title"
          :src="frameUrl"
          @load="onFrameLoad"
          sandbox="allow-scripts allow-forms allow-popups"
          class="h-full w-full border-0 bg-[#ffffff]"
          :class="dragging || assembling ? 'pointer-events-none' : ''"
        />
        <button
          v-if="assembling"
          type="button"
          class="absolute inset-0 z-10 cursor-pointer"
          :aria-label="t('prototype.skipAssembly')"
          data-testid="prototype-assembly-skip"
          @click.stop="finishAssembly"
        />
      </div>
      <PrototypeResizeHandles :zoom="zoom" :active="resizing" @start="(edge, event) => emit('resizeStart', edge, event)" />
    </div>
  </div>
</template>
