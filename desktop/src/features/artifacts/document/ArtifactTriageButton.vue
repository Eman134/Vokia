<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import type { ArtifactDocument } from '../artifactApi'
import { hasTriageContent, useArtifactTriage } from '../useArtifactTriage'
import { useArtifacts } from '../useArtifacts'

const props = defineProps<{ document: ArtifactDocument }>()

const { t } = useI18n()
const artifacts = useArtifacts()
const triage = useArtifactTriage()
const pending = computed(() => artifacts.loadedProjectId !== null && triage.isPending(artifacts.loadedProjectId, props.document.id))
const failure = computed(() => (artifacts.loadedProjectId === null ? undefined : triage.failureOf(artifacts.loadedProjectId, props.document.id)))

function start(): void {
  if (artifacts.loadedProjectId !== null) void triage.enqueue(artifacts.loadedProjectId, [props.document])
}
</script>

<template>
  <span v-if="failure" role="alert" class="min-w-0 wrap-break-word text-caption text-danger" data-testid="artifact-triage-error">{{ failure }}</span>
  <UiButton v-if="hasTriageContent(document)" variant="quiet" size="sm" :disabled="pending" data-testid="artifact-triage" @press="start">
    {{ pending ? t('artifacts.triage.running') : t('artifacts.triage.action') }}
  </UiButton>
</template>
