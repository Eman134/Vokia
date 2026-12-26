<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import PrototypePreview from './PrototypePreview.vue'
import UiMarker from '../../ui/UiMarker.vue'
import UiProgress from '../../ui/UiProgress.vue'
import { tagLabel, tagMarkerTone } from '../backlog/tags'
import type { ArtifactSummary } from './artifactApi'
import type { ChecklistProgress } from './artifactChecks'
import { CARD_CLASSES, CARD_FOOTER_CLASSES, SUMMARY_LINES_CLASSES, WRAP_CLASSES, sheetTilt } from './artifactCardClasses'
import { fileNameOf } from './preview/artifactMedia'
import { plainSummary, updatedAgo } from './artifactsCopy'

defineProps<{
  summary: ArtifactSummary
  kindLabel: string
  progress?: ChecklistProgress
}>()

defineEmits<{ open: [] }>()
const { t } = useI18n()
const PROTOTYPE_KIND = 'prototipo'
</script>

<template>
  <button type="button" :class="CARD_CLASSES" :style="sheetTilt(summary.id)" :aria-label="t('artifacts.openArtifactAria', { title: summary.title })" @click="$emit('open')">
    <PrototypePreview v-if="summary.kind === PROTOTYPE_KIND" :id="summary.id" :title="summary.title" :updated-at="summary.updatedAt" />
    <span :class="['min-w-0 text-control font-semibold text-ink', WRAP_CLASSES]">{{ summary.title }}</span>
    <span v-if="summary.summary && summary.kind !== PROTOTYPE_KIND" :class="['text-tiny leading-snug text-muted', SUMMARY_LINES_CLASSES, WRAP_CLASSES]">{{ plainSummary(summary.summary) }}</span>
    <span v-else-if="summary.filePath && summary.kind !== PROTOTYPE_KIND && fileNameOf(summary.filePath) !== summary.title" class="truncate font-mono text-tiny text-muted" :title="summary.filePath">{{ fileNameOf(summary.filePath) }}</span>
    <span v-else-if="summary.sourceUrl && summary.sourceUrl !== summary.title" class="truncate font-mono text-tiny text-muted" :title="summary.sourceUrl">{{ summary.sourceUrl }}</span>
    <span v-if="summary.tags.length" class="flex flex-wrap gap-1">
      <UiMarker v-for="tag in summary.tags" :key="tag" :tone="tagMarkerTone(tag)" class="text-tiny">{{ tagLabel(tag) }}</UiMarker>
    </span>
    <span :class="CARD_FOOTER_CLASSES">
      <template v-if="progress && progress.total > 0">
        <span class="flex flex-wrap justify-between gap-x-3">
          <span>{{ t('artifacts.checkedItems', { done: progress.done, total: progress.total }) }}</span>
          <span>{{ progress.percent }}%</span>
        </span>
        <UiProgress :value="progress.percent" pencil />
      </template>
      <span>{{ kindLabel }} · {{ updatedAgo(summary.updatedAt) }}</span>
    </span>
  </button>
</template>
