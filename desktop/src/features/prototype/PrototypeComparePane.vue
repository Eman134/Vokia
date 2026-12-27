<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { currentLocale } from '../../i18n'
import type { ArtifactVersion } from '../artifacts/artifactApi'
import { buildPrototypeSrcdoc, inlineAssets, prototypeThemeCss } from './prototypeHtmlBridge'
import { registerPrototypeFrame } from './prototypeFrameUrl'
import { parsePrototypeBody } from './prototypeTypes'

const props = defineProps<{ version: ArtifactVersion }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const proto = computed(() => parsePrototypeBody(props.version.body, props.version.title))
const when = computed(() => new Date(props.version.createdAt).toLocaleString(currentLocale(), { dateStyle: 'short', timeStyle: 'short' }))
const frameUrls = ref<Record<string, string>>({})
let loadRun = 0

watch(
  proto,
  async (current) => {
    const run = ++loadRun
    const themeCss = prototypeThemeCss(current)
    const entries = await Promise.all(
      current.frames.map(async (frame) => {
        const doc = buildPrototypeSrcdoc(frame.id, inlineAssets(frame.html, current.assets), themeCss, 'inspect')
        return [frame.id, await registerPrototypeFrame(doc)] as const
      }),
    )
    if (run === loadRun) frameUrls.value = Object.fromEntries(entries)
  },
  { immediate: true },
)
</script>

<template>
  <div class="flex flex-col gap-2" data-no-pan data-testid="prototype-compare-pane">
    <div class="flex items-center gap-2 text-meta text-muted">
      <span class="rounded-sm bg-surface-2 px-1.5 py-0.5 font-semibold text-ink">{{ t('prototype.history.before') }}</span>
      <span class="truncate">{{ version.label || t('prototype.history.untitled') }} · {{ when }}</span>
      <button type="button" class="cursor-pointer rounded-sm px-1.5 text-muted hover:bg-hover hover:text-ink" :aria-label="t('common.close')" @click="emit('close')">×</button>
    </div>
    <div class="flex items-start gap-10">
      <div v-for="frame in proto.frames" :key="frame.id" class="flex flex-col gap-1">
        <span class="truncate text-meta font-medium text-muted">{{ frame.title }}</span>
        <div class="overflow-hidden rounded-md border border-dashed border-line bg-surface opacity-90" :style="{ width: `${frame.width}px`, height: `${frame.height}px` }">
          <iframe v-if="frameUrls[frame.id]" :title="frame.title" :src="frameUrls[frame.id]" sandbox="allow-scripts" class="pointer-events-none h-full w-full border-0 bg-[#ffffff]" />
        </div>
      </div>
    </div>
  </div>
</template>
