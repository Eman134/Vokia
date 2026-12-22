<script lang="ts">
import { t as translate } from '../../i18n'
export const UPDATE_READY_HINT = translate('updater.readyHint')
export const RESTART_LABEL = translate('updater.restart')
</script>

<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiProgress from '../../ui/UiProgress.vue'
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
    v-if="updater.status !== 'idle' && updater.presentation === 'toast'"
    role="status"
    aria-live="polite"
    data-testid="update-toast-balloon"
    class="fixed right-4 bottom-4 z-50 flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5 shadow-paper"
  >
    <div class="flex items-start justify-between gap-2">
      <div class="min-w-0">
        <p class="text-caption font-semibold text-ink">
          {{
            updater.status === 'ready'
              ? t('updater.toast.readyTitle', { version: updater.version })
              : t('updater.toast.availableTitle', { version: updater.version })
          }}
        </p>
        <p v-if="updater.currentVersion && updater.status !== 'ready'" class="mt-0.5 text-tiny text-muted">
          {{ t('updater.toast.currentHint', { current: updater.currentVersion }) }}
        </p>
      </div>
      <UiCloseButton v-if="!updater.busy" @press="void updater.dismissToast()" />
    </div>

    <UiProgress v-if="updater.busy" :value="updater.progressPercent ?? 0" />
    <p v-if="updater.installError" class="text-tiny text-danger">{{ updater.installError }}</p>

    <div class="flex items-center justify-end gap-1.5">
      <template v-if="updater.status === 'ready'">
        <UiButton variant="quiet" size="sm" @press="void updater.dismissToast()">
          {{ t('updater.toast.dismiss') }}
        </UiButton>
        <UiButton variant="primary" size="sm" @press="void updater.restart()">
          {{ t('updater.restart') }}
        </UiButton>
      </template>
      <template v-else-if="updater.status === 'failed'">
        <UiButton variant="quiet" size="sm" @press="void updater.dismissToast()">
          {{ t('common.close') }}
        </UiButton>
      </template>
      <template v-else>
        <UiButton variant="quiet" size="sm" :disabled="updater.busy" @press="void updater.dismissToast()">
          {{ t('updater.toast.dismiss') }}
        </UiButton>
        <UiButton variant="primary" size="sm" :disabled="updater.busy" @press="void updater.install()">
          {{ installLabel }}
        </UiButton>
      </template>
    </div>
  </div>

  <div
    v-if="updater.status !== 'idle' && updater.presentation === 'modal'"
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
          <h2 id="update-prompt-title" class="text-control font-bold text-ink">{{ updater.readyText }}</h2>
          <p class="text-caption text-muted">{{ t('updater.readyHint') }}</p>
        </div>
      </template>
      <template v-else>
        <h2 id="update-prompt-title" class="text-control font-bold text-ink">{{ t('updater.newVersionAvailable') }}</h2>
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
