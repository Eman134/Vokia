<script lang="ts">
import { t as translate } from '../../i18n'
export const UPDATE_READY_HINT = translate('updater.readyHint')
export const RESTART_LABEL = translate('updater.restart')
</script>

<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import VokiaMascot from '../brand/VokiaMascot.vue'
import MarkdownText from '../team/MarkdownText.vue'
import { useUpdater } from './useUpdater'

const { t, locale } = useI18n()
const updater = useUpdater()

const releaseDate = computed<string | null>(() => {
  if (updater.releaseDate === null) {
    return null
  }
  const parsed = new Date(updater.releaseDate)
  return Number.isNaN(parsed.getTime()) ? null : parsed.toLocaleDateString(locale.value)
})

const installLabel = computed<string>(() => {
  if (updater.status === 'installing') {
    return t('updater.installing')
  }
  if (updater.status === 'downloading') {
    return updater.progressPercent === null
      ? t('updater.downloading')
      : `${t('updater.downloading')} ${updater.progressPercent}%`
  }
  return t('updater.installNow')
})
</script>

<template>
  <div
    v-if="updater.status !== 'idle'"
    class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
  >
    <section
      role="dialog"
      aria-modal="true"
      aria-labelledby="update-prompt-title"
      class="relative w-130 max-w-full rounded-md border border-line bg-surface p-6 shadow-paper"
    >
      <UiCloseButton v-if="!updater.busy" class="absolute right-3 top-3 z-10" @press="updater.dismissUpdate()" />
      <template v-if="updater.status === 'ready'">
        <div class="flex flex-col items-center gap-3 text-center">
          <VokiaMascot look="atualizacao-pronta" />
          <h2 id="update-prompt-title" class="text-section text-ink">{{ updater.readyText }}</h2>
          <p class="text-caption text-muted">{{ t('updater.readyHint') }}</p>
        </div>
      </template>
      <template v-else>
        <h2 id="update-prompt-title" class="text-section text-ink">{{ t('updater.newVersionAvailable') }}</h2>
        <p class="mt-1 text-caption text-muted">
          {{ t('updater.versionInstalled', { version: updater.version, current: updater.currentVersion }) }}
        </p>
        <p v-if="releaseDate" class="text-caption text-muted">{{ t('updater.publishedOn', { date: releaseDate }) }}</p>

        <div class="mt-4 max-h-64 overflow-y-auto rounded-md bg-surface-2 p-3 [&_code]:bg-surface">
          <MarkdownText v-if="updater.notes" :text="updater.notes" />
          <p v-else class="text-control text-muted">{{ t('updater.noReleaseNotes') }}</p>
        </div>
      </template>

      <p v-if="updater.installError" class="mt-4 text-small text-danger">{{ updater.installError }}</p>

      <div class="mt-6 flex justify-end gap-2">
        <button
          v-if="updater.status === 'ready'"
          type="button"
          class="h-9 rounded-md bg-ink px-3.5 text-control font-medium text-bg"
          @click="updater.restart()"
        >
          {{ t('updater.restart') }}
        </button>
        <button
          v-else-if="updater.status === 'failed'"
          type="button"
          class="h-9 rounded-md bg-surface-2 px-3.5 text-control font-medium text-ink"
          @click="updater.dismissUpdate()"
        >
          {{ t('common.close') }}
        </button>
        <template v-else>
          <button
            type="button"
            class="h-9 rounded-md px-3.5 text-control font-medium text-muted disabled:opacity-40"
            :disabled="updater.busy"
            @click="updater.dismissUpdate()"
          >
            {{ t('updater.later') }}
          </button>
          <button
            type="button"
            class="h-9 rounded-md bg-ink px-3.5 text-control font-medium text-bg disabled:opacity-40"
            :disabled="updater.busy"
            @click="updater.install()"
          >
            {{ installLabel }}
          </button>
        </template>
      </div>
    </section>
  </div>

  <div
    v-if="updater.checkError"
    class="fixed top-6 right-6 z-50 flex max-w-sm items-start gap-3 rounded-md border border-line bg-surface px-3.5 py-3 shadow-paper"
  >
    <p class="text-caption text-muted">{{ updater.checkError }}</p>
    <button
      type="button"
      class="h-7.5 shrink-0 rounded-sm px-3.5 text-control font-medium text-muted"
      @click="updater.dismissCheckError()"
    >
      {{ t('common.close') }}
    </button>
  </div>
</template>
