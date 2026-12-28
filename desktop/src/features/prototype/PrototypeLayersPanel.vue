<script setup lang="ts">
import { Copy, Trash2, Upload } from 'lucide-vue-next'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { SIDE_PANEL_WIDTH_REM } from './prototypeLayout'
import type { PrototypeDocument } from './prototypeTypes'

export interface OutlineNode {
  selector: string
  path: string
  tag: string
  text: string
  children: OutlineNode[]
}

const props = defineProps<{
  proto: PrototypeDocument
  activeFrameId: string | null
  loadOutline: (frameId: string) => Promise<OutlineNode | null>
}>()
const emit = defineEmits<{
  pick: [target: { frameId: string; path: string }]
  hover: [target: { frameId: string; path: string } | null]
  upload: [file: File]
  removeAsset: [name: string]
  copied: [reference: string]
  close: []
}>()

const SECTION_TITLE = 'px-3 pt-3 pb-1 text-tiny font-semibold tracking-wide text-muted uppercase'
const ROW_CLASSES = `flex w-full cursor-pointer items-center gap-1.5 truncate rounded-sm py-1 pr-2 text-left text-caption text-ink hover:bg-hover ${INK_FOCUS_CLASSES}`
const ICON_BUTTON = `grid size-6 shrink-0 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
const INDENT_PX = 12
const BASE_INDENT_PX = 8

const { t } = useI18n()
const frameId = ref<string | null>(props.activeFrameId ?? props.proto.frames[0]?.id ?? null)
const outline = ref<OutlineNode | null>(null)
const fileInput = ref<HTMLInputElement>()

function flatten(node: OutlineNode | null, depth = 0): { node: OutlineNode; depth: number }[] {
  if (!node) return []
  return [{ node, depth }, ...node.children.flatMap((child) => flatten(child, depth + 1))]
}

const rows = computed(() => flatten(outline.value))
const assetNames = computed(() => Object.keys(props.proto.assets))

async function load(): Promise<void> {
  outline.value = frameId.value ? await props.loadOutline(frameId.value) : null
}

watch(() => props.activeFrameId, (next) => {
  if (next) frameId.value = next
})
watch([frameId, () => props.proto], () => void load(), { immediate: true })

function hover(path: string | null): void {
  emit('hover', frameId.value && path !== null ? { frameId: frameId.value, path } : null)
}

onBeforeUnmount(() => hover(null))

function onFiles(event: Event): void {
  const input = event.target as HTMLInputElement
  for (const file of Array.from(input.files ?? [])) emit('upload', file)
  input.value = ''
}

async function copyReference(name: string): Promise<void> {
  const reference = `asset:${name}`
  await navigator.clipboard.writeText(reference).catch(() => undefined)
  emit('copied', reference)
}
</script>

<template>
  <aside class="flex shrink-0 flex-col overflow-y-auto border-l border-line bg-surface" :style="{ width: `${SIDE_PANEL_WIDTH_REM}rem` }" data-testid="prototype-layers-panel" @keydown.escape.stop="emit('close')">
    <div class="flex items-center justify-between border-b border-line px-3 py-2">
      <span class="text-caption font-semibold text-ink">{{ t('prototype.layersTitle') }}</span>
      <button type="button" :class="ICON_BUTTON" :aria-label="t('common.close')" @click="emit('close')">×</button>
    </div>
    <div class="px-3 pt-2">
      <select v-model="frameId" :aria-label="t('prototype.layersFrame')" class="h-7 w-full cursor-pointer rounded-sm border border-line bg-surface px-1.5 text-caption text-ink">
        <option v-for="frame in proto.frames" :key="frame.id" :value="frame.id">{{ frame.title }}</option>
      </select>
    </div>
    <div class="flex flex-col py-1">
      <button
        v-for="(row, index) in rows"
        :key="`${row.node.path}-${index}`"
        type="button"
        :class="ROW_CLASSES"
        :style="{ paddingLeft: `${BASE_INDENT_PX + row.depth * INDENT_PX}px` }"
        :title="row.node.path"
        @click="frameId && emit('pick', { frameId, path: row.node.path })"
        @mouseenter="hover(row.node.path)"
        @mouseleave="hover(null)"
        @focus="hover(row.node.path)"
        @blur="hover(null)"
      >
        <span class="shrink-0 font-mono text-tiny text-accent">{{ row.node.tag }}</span>
        <span class="truncate text-muted">{{ row.node.text || row.node.selector }}</span>
      </button>
      <p v-if="rows.length === 0" class="px-3 py-2 text-tiny text-muted">{{ t('prototype.layersEmpty') }}</p>
    </div>

    <p :class="SECTION_TITLE">{{ t('prototype.assetsTitle') }}</p>
    <div class="flex flex-col gap-0.5 px-2 pb-3">
      <div v-for="name in assetNames" :key="name" class="flex items-center gap-1 rounded-sm px-1 py-0.5 hover:bg-hover">
        <img v-if="proto.assets[name]?.startsWith('data:image')" :src="proto.assets[name]" alt="" class="size-6 shrink-0 rounded-sm border border-line object-cover" />
        <span class="min-w-0 flex-1 truncate font-mono text-tiny text-ink">{{ t('prototype.assetRef', { name }) }}</span>
        <button type="button" :class="ICON_BUTTON" :title="t('prototype.copyAssetRef')" :aria-label="t('prototype.copyAssetRef')" @click="copyReference(name)">
          <UiIcon :icon="Copy" :size="12" />
        </button>
        <button type="button" :class="ICON_BUTTON" :title="t('common.delete')" :aria-label="t('common.delete')" @click="emit('removeAsset', name)">
          <UiIcon :icon="Trash2" :size="12" />
        </button>
      </div>
      <button type="button" :class="[ROW_CLASSES, 'pl-1 text-muted']" data-testid="prototype-asset-upload" @click="fileInput?.click()">
        <UiIcon :icon="Upload" :size="12" />
        {{ t('prototype.assetUpload') }}
      </button>
      <p class="px-1 text-tiny text-faint">{{ t('prototype.assetHint') }}</p>
      <input ref="fileInput" type="file" multiple accept="image/png,image/jpeg,image/gif,image/webp,image/svg+xml,.woff,.woff2" class="hidden" @change="onFiles" />
    </div>
  </aside>
</template>
