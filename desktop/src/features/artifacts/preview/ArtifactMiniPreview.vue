<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName } from '../../team/agents'
import type { LinkedArtifact } from '../../team/taskCard/taskCardApi'
import { fileNameOf, fileUrlOf, mediaKindOf } from './artifactMedia'

const props = defineProps<{ artifact: LinkedArtifact }>()
const emit = defineEmits<{ open: [artifact: LinkedArtifact] }>()
const { t } = useI18n()

const FRAME_CLASSES =
  'relative flex w-56 min-w-0 flex-col overflow-hidden rounded-md border border-line bg-surface hover:border-ink-pen focus-within:border-ink-pen'
// O botão cobre o card inteiro; só o player de áudio fica acima dele para continuar tocável no próprio chat.
const OPEN_CLASSES = 'absolute inset-0 cursor-pointer rounded-md focus-visible:outline-2 focus-visible:outline-ink-pen'
const MEDIA_CLASSES = 'pointer-events-none block h-32 w-full bg-surface-2 object-cover'
const PLACEHOLDER_CLASSES = 'flex h-32 w-full items-center justify-center bg-surface-2 font-mono text-caption uppercase text-muted'

const kind = computed(() => mediaKindOf(props.artifact.filePath))
const url = computed(() => fileUrlOf(props.artifact.filePath))
const caption = computed(() => {
  const by = props.artifact.author ? agentName(props.artifact.author) : t('artifacts.document.anonymousAuthor')
  const type = kind.value === null ? t('taskCard.artifact.document') : t(`taskCard.artifact.kind.${kind.value}`)
  return `${type} · ${by}`
})
</script>

<template>
  <article :class="FRAME_CLASSES" :data-testid="`artifact-mini-${artifact.id}`">
    <img v-if="kind === 'image'" :src="url" :alt="artifact.title" :class="MEDIA_CLASSES" loading="lazy" />
    <div v-else-if="kind === 'video'" class="relative">
      <video :src="url" preload="metadata" muted :class="MEDIA_CLASSES" />
      <span
        class="pointer-events-none absolute inset-0 m-auto flex size-10 items-center justify-center rounded-full bg-surface/85 text-ink"
        aria-hidden="true"
      >
        ▶
      </span>
    </div>
    <div v-else-if="kind === 'audio'" class="flex h-32 w-full flex-col justify-center gap-2 bg-surface-2 px-3">
      <span class="truncate font-mono text-caption text-muted">{{ fileNameOf(artifact.filePath) }}</span>
      <audio :src="url" controls preload="metadata" class="relative z-10 w-full" />
    </div>
    <iframe
      v-else-if="kind === 'pdf'"
      :src="url"
      :title="artifact.title"
      tabindex="-1"
      :class="[MEDIA_CLASSES, 'bg-surface']"
    />
    <div v-else-if="kind === 'other'" :class="PLACEHOLDER_CLASSES">{{ fileNameOf(artifact.filePath) }}</div>
    <p v-else class="line-clamp-5 h-32 w-full bg-surface-2 px-3 py-2 text-meta leading-[1.35] text-muted">
      {{ artifact.summary }}
    </p>
    <span class="flex min-w-0 flex-col gap-0.5 px-2.5 py-2">
      <span class="truncate text-label font-semibold text-ink">{{ artifact.title }}</span>
      <span class="truncate text-tiny text-muted">{{ caption }}</span>
    </span>
    <button
      type="button"
      :class="OPEN_CLASSES"
      :aria-label="t('taskCard.artifact.openAria', { title: artifact.title })"
      @click="emit('open', artifact)"
    />
  </article>
</template>
