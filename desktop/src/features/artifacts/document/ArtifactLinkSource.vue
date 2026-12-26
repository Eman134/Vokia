<script setup lang="ts">
import { Link2 } from 'lucide-vue-next'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import type { ArtifactDocument } from '../artifactApi'
import { useArtifacts } from '../useArtifacts'

const props = defineProps<{ document: ArtifactDocument }>()
const { t } = useI18n()
const artifacts = useArtifacts()
const reading = ref(false)

async function retry(): Promise<void> {
  reading.value = true
  await artifacts.refreshLink(props.document.id)
  reading.value = false
}
</script>

<template>
  <section :aria-label="t('artifacts.link.sourceAria')" class="flex min-w-0 flex-col gap-2 rounded-md border border-line bg-surface-2 p-3">
    <a
      :href="document.sourceUrl"
      target="_blank"
      rel="noopener noreferrer"
      class="flex min-w-0 cursor-pointer items-center gap-2 text-small text-accent underline"
      data-testid="artifact-link-source"
    >
      <UiIcon :icon="Link2" :size="14" class="shrink-0" />
      <span class="min-w-0 truncate" :title="document.sourceUrl">{{ document.sourceUrl }}</span>
    </a>
    <div v-if="document.extractionError" class="flex items-start justify-between gap-3">
      <div role="status" class="min-w-0 border-l-2 border-graphite pl-3 text-small text-ink" data-testid="artifact-link-extraction-error">
        <p>{{ document.body.trim() ? t('artifacts.link.extractionPartial') : t('artifacts.link.extractionFailed') }}</p>
        <p class="wrap-break-word whitespace-pre-line text-caption text-muted">{{ document.extractionError }}</p>
      </div>
      <UiButton variant="quiet" size="sm" :disabled="reading || artifacts.saving" data-testid="artifact-link-retry" @press="retry">
        {{ reading ? t('artifacts.link.retrying') : t('artifacts.link.retry') }}
      </UiButton>
    </div>
  </section>
</template>
