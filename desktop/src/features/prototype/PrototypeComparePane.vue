<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { currentLocale } from '../../i18n'
import type { ArtifactVersion } from '../artifacts/artifactApi'
import { buildPrototypeSrcdoc, inlineAssets, prototypeThemeCss } from './prototypeHtmlBridge'
import { parsePrototypeBody } from './prototypeTypes'

const props = defineProps<{ version: ArtifactVersion }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const proto = computed(() => parsePrototypeBody(props.version.body, props.version.title))
const when = computed(() => new Date(props.version.createdAt).toLocaleString(currentLocale(), { dateStyle: 'short', timeStyle: 'short' }))
const srcdocOf = (frameId: string, html: string) => buildPrototypeSrcdoc(frameId, inlineAssets(html, proto.value.assets), prototypeThemeCss(proto.value), 'inspect')
</script>

<template>
  <div class="flex flex-col gap-2" data-no-pan data-testid="prototype-compare-pane">
    <div class="flex items-center gap-2 text-[11.5px] text-muted">
      <span class="rounded-sm bg-surface-2 px-1.5 py-0.5 font-semibold text-ink">{{ t('prototype.history.before') }}</span>
      <span class="truncate">{{ version.label || t('prototype.history.untitled') }} · {{ when }}</span>
      <button type="button" class="cursor-pointer rounded-sm px-1.5 text-muted hover:bg-hover hover:text-ink" :aria-label="t('common.close')" @click="emit('close')">×</button>
    </div>
    <div class="flex items-start gap-10">
      <div v-for="frame in proto.frames" :key="frame.id" class="flex flex-col gap-1">
        <span class="truncate text-[11.5px] font-medium text-muted">{{ frame.title }}</span>
        <div class="overflow-hidden rounded-md border border-dashed border-line bg-surface opacity-90" :style="{ width: `${frame.width}px`, height: `${frame.height}px` }">
          <iframe :title="frame.title" :srcdoc="srcdocOf(frame.id, frame.html)" sandbox="allow-scripts" class="pointer-events-none h-full w-full border-0 bg-white" />
        </div>
      </div>
    </div>
  </div>
</template>
