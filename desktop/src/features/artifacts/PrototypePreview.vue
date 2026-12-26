<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { entryFrameOf, previewSrcdoc } from '../prototype/prototypePreview'
import { parsePrototypeBody } from '../prototype/prototypeTypes'
import { useProjects } from '../projects/useProjects'
import { fetchArtifact } from './artifactApi'

const props = defineProps<{ id: string; title: string; updatedAt: number }>()

const PREVIEW_CLASSES = 'pointer-events-none relative h-32 w-full overflow-hidden rounded-sm border border-line bg-surface-2'
const MIN_SCALE = 0.05

const { t } = useI18n()
const projects = useProjects()
const box = ref<HTMLElement>()
const boxWidth = ref(0)
const failed = ref(false)
const preview = ref<{ srcdoc: string; width: number; height: number } | null>(null)
let observer: ResizeObserver | undefined

const scale = computed(() => (preview.value ? Math.max(boxWidth.value / preview.value.width, MIN_SCALE) : 1))
const frameStyle = computed(() =>
  preview.value
    ? { width: `${preview.value.width}px`, height: `${preview.value.height}px`, transform: `scale(${scale.value})`, transformOrigin: 'top left' }
    : {},
)

async function load(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined) return
  try {
    const document = await fetchArtifact(projectId, props.id)
    const proto = parsePrototypeBody(document.body, document.title)
    const frame = entryFrameOf(proto)
    failed.value = frame === null
    preview.value = frame ? { srcdoc: previewSrcdoc(proto, frame), width: frame.width, height: frame.height } : null
  } catch {
    failed.value = true
  }
}

onMounted(() => {
  void load()
  if (!box.value) return
  observer = new ResizeObserver(([entry]) => (boxWidth.value = entry?.contentRect.width ?? 0))
  observer.observe(box.value)
})
onBeforeUnmount(() => observer?.disconnect())
watch(() => props.updatedAt, () => void load())
</script>

<template>
  <div ref="box" :class="PREVIEW_CLASSES" data-testid="prototype-preview">
    <iframe
      v-if="preview"
      :srcdoc="preview.srcdoc"
      :title="t('artifacts.prototypePreview', { title })"
      sandbox=""
      tabindex="-1"
      loading="lazy"
      class="absolute top-0 left-0 border-0 bg-[#ffffff]"
      :style="frameStyle"
    />
    <span v-else class="flex h-full flex-col items-center justify-center gap-2 text-muted" :title="failed ? t('artifacts.prototypeNoPreview') : undefined">
      <svg class="h-24 w-36" viewBox="0 0 144 96" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="6" y="8" width="84" height="58" rx="5" />
        <path d="M6 20h84" />
        <circle cx="14" cy="14" r="1.4" fill="currentColor" />
        <circle cx="20" cy="14" r="1.4" fill="currentColor" />
        <rect x="14" y="27" width="40" height="6" rx="2" />
        <path d="M14 40h60M14 47h48" />
        <rect x="14" y="54" width="22" height="7" rx="3" class="text-accent" stroke="currentColor" />
        <rect x="96" y="30" width="38" height="62" rx="6" />
        <path d="M108 36h14" />
        <rect x="102" y="44" width="26" height="14" rx="2" />
        <path d="M102 66h26M102 72h18" />
        <path d="M90 52c4 0 6-2 8-6" stroke-dasharray="3 3" class="text-accent" />
      </svg>
      <span v-if="failed" class="text-caption">{{ t('artifacts.prototypeNoPreview') }}</span>
    </span>
  </div>
</template>
