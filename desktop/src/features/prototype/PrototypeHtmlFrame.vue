<script setup lang="ts">
import { Code2, Copy, Files, Trash2 } from 'lucide-vue-next'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { buildPrototypeSrcdoc, tokenCssBlock, type HtmlElementSelection } from './prototypeHtmlBridge'
import { DEVICE_PRESETS, type PrototypeDevice, type PrototypeFrame, type PrototypeTokens } from './prototypeTypes'

const props = defineProps<{
  frame: PrototypeFrame
  tokens: PrototypeTokens
  panMode: boolean
  highlighted: boolean
  codeOpen: boolean
  canDelete: boolean
}>()

const emit = defineEmits<{
  select: [payload: { selection: HtmlElementSelection; iframeRect: DOMRect }]
  pan: [payload: { dx: number; dy: number }]
  resize: [payload: { frameId: string; device: PrototypeDevice; width: number; height: number }]
  toggleCode: [frameId: string]
  copyHtml: [frameId: string]
  duplicate: [frameId: string]
  delete: [frameId: string]
}>()

const { t } = useI18n()
const iframeRef = ref<HTMLIFrameElement>()

const srcdoc = computed(() => buildPrototypeSrcdoc(props.frame.id, props.frame.html ?? '', props.tokens))

// O modo segue por postMessage: reconstruir o srcdoc recarregaria o frame.
function postMode(): void {
  iframeRef.value?.contentWindow?.postMessage({ type: 'vokia-proto-mode', pan: props.panMode }, '*')
}

watch(() => props.panMode, postMode)
watch(
  () => props.highlighted,
  (on) => {
    if (!on) iframeRef.value?.contentWindow?.postMessage({ type: 'vokia-proto-clear-selection' }, '*')
  },
)

watch(
  () => props.tokens,
  (tokens) => {
    iframeRef.value?.contentWindow?.postMessage(
      { type: 'vokia-proto-tokens', css: tokenCssBlock(tokens) },
      '*',
    )
  },
  { deep: true },
)

function onMessage(event: MessageEvent): void {
  const data = event.data
  if (!data || typeof data !== 'object' || event.source !== iframeRef.value?.contentWindow) return
  if (data.type === 'vokia-proto-pan') return emit('pan', { dx: Number(data.dx) || 0, dy: Number(data.dy) || 0 })
  if (data.type !== 'vokia-proto-select' || data.frameId !== props.frame.id) return
  const iframe = iframeRef.value
  if (!iframe) return
  emit('select', {
    selection: {
      frameId: data.frameId,
      selector: String(data.selector ?? ''),
      tag: String(data.tag ?? 'div'),
      text: String(data.text ?? ''),
      outerHtml: String(data.outerHtml ?? ''),
      rect: data.rect ?? { left: 0, top: 0, width: 0, height: 0 },
      pointer: data.pointer ?? { x: 0, y: 0 },
    },
    iframeRect: iframe.getBoundingClientRect(),
  })
}

function onDeviceChange(event: Event): void {
  const value = (event.target as HTMLSelectElement).value as PrototypeDevice
  const preset = DEVICE_PRESETS.find((item) => item.id === value)
  if (!preset) return
  emit('resize', { frameId: props.frame.id, device: preset.id, width: preset.width, height: preset.height })
}

onMounted(() => window.addEventListener('message', onMessage))
onUnmounted(() => window.removeEventListener('message', onMessage))
</script>

<template>
  <div class="flex flex-col gap-2" data-testid="prototype-html-frame" :data-frame-id="frame.id" @click.stop>
    <div data-no-pan class="flex items-center justify-between gap-2 px-0.5 text-[11.5px] font-medium text-muted">
      <div class="flex min-w-0 items-center gap-2">
        <span class="truncate font-semibold text-ink">{{ frame.title }}</span>
        <select
          :value="frame.device ?? 'custom'"
          class="cursor-pointer rounded-sm border border-line bg-surface px-1.5 py-0.5 font-mono text-[10.5px] text-muted outline-none hover:text-ink"
          :aria-label="frame.title"
          @change="onDeviceChange"
        >
          <option v-for="preset in DEVICE_PRESETS" :key="preset.id" :value="preset.id">
            {{ preset.label }} ({{ preset.width }}×{{ preset.height }})
          </option>
        </select>
      </div>
      <div class="flex shrink-0 items-center gap-0.5">
        <button
          type="button"
          class="inline-flex h-6 cursor-pointer items-center gap-1 rounded-sm px-1.5 text-[11px] transition-colors"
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

    <div
      data-proto-frame
      class="overflow-hidden rounded-md border border-line bg-surface shadow-bar"
      :style="{ width: `${frame.width}px`, height: `${frame.height}px` }"
    >
      <iframe
        ref="iframeRef"
        :title="frame.title"
        :srcdoc="srcdoc"
        @load="postMode"
        sandbox="allow-scripts allow-forms allow-popups"
        class="h-full w-full border-0 bg-white"
      />
    </div>
  </div>
</template>
