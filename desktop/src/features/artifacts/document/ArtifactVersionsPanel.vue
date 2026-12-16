<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import type { ArtifactVersion } from '../artifactApi'

defineProps<{
  versions: ArtifactVersion[]
  loading?: boolean
  saving?: boolean
  showSaveInput?: boolean
}>()

const emit = defineEmits<{
  close: []
  save: [label: string]
  restore: [versionId: number]
}>()

const { t, locale } = useI18n()
const versionLabel = ref('')

function formatDate(timestamp: number): string {
  return new Date(timestamp).toLocaleString(locale.value)
}

function submitSave(): void {
  emit('save', versionLabel.value.trim())
  versionLabel.value = ''
}
</script>

<template>
  <section
    class="flex flex-col gap-3 rounded-md border border-line bg-surface-2 p-4"
    :aria-label="t('artifacts.document.versions.ariaLabel')"
    data-testid="artifact-versions-panel"
  >
    <div class="flex items-center justify-between gap-2">
      <h4 class="text-label font-semibold text-ink">{{ t('artifacts.document.versions.title') }}</h4>
      <UiButton variant="quiet" size="sm" @press="emit('close')">{{ t('common.close') }}</UiButton>
    </div>

    <form v-if="showSaveInput" class="flex flex-wrap items-center gap-2" @submit.prevent="submitSave">
      <input
        v-model="versionLabel"
        type="text"
        :placeholder="t('artifacts.document.versions.labelPlaceholder')"
        class="h-8 min-w-48 flex-1 rounded-md border border-line bg-surface px-2.5 text-small text-ink placeholder:text-muted focus:border-accent focus:outline-none"
        data-testid="artifact-version-label-input"
      />
      <UiButton type="submit" variant="primary" size="sm" :disabled="saving" data-testid="artifact-version-save-submit">
        {{ t('artifacts.document.versions.saveButton') }}
      </UiButton>
    </form>

    <p v-if="loading" class="text-small text-muted">{{ t('artifacts.document.versions.loading') }}</p>
    <p v-else-if="versions.length === 0" class="text-small text-muted">{{ t('artifacts.document.versions.empty') }}</p>
    <ul v-else class="flex flex-col gap-2">
      <li
        v-for="version in versions"
        :key="version.id"
        class="flex flex-wrap items-center justify-between gap-2 rounded-sm border border-line bg-surface px-3 py-2"
      >
        <div class="min-w-0 flex-1">
          <p class="truncate text-small font-medium text-ink">
            {{ version.label || version.title }}
          </p>
          <p class="text-tiny text-muted">
            {{ formatDate(version.createdAt) }}
            <template v-if="version.tabs.length > 1">
              · {{ t('artifacts.cardPreview.tabsCount', { count: version.tabs.length }) }}
            </template>
          </p>
        </div>
        <UiButton variant="quiet" size="sm" :disabled="saving" @press="emit('restore', version.id)">
          {{ t('artifacts.document.versions.restore') }}
        </UiButton>
      </li>
    </ul>
  </section>
</template>
