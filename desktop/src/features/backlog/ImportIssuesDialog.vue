<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useProjects } from '../projects/useProjects'
import type { IssueProvider } from './issueSyncApi'
import LinearKeyField from './LinearKeyField.vue'
import { issueSelectionKey, useIssueImport } from './useIssueImport'
import { useBacklog } from './useBacklog'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ close: [] }>()

const SEARCH_CLASSES = `h-8 min-w-0 flex-1 rounded-md border border-line bg-paper px-3 text-caption text-ink placeholder:text-muted ${INK_FOCUS_CLASSES}`
const LABEL_CLASSES = 'rounded-sm bg-surface-2 px-1 text-tiny text-muted'

const { t } = useI18n()
const projects = useProjects()
const backlog = useBacklog()
const importer = useIssueImport(
  () => projects.selected?.id,
  async (projectId) => {
    await backlog.load(projectId)
  },
)
const dialogRef = ref<HTMLElement | null>(null)
let previousFocus: HTMLElement | null = null

const providerOptions = computed(() => [
  { value: 'github' as IssueProvider, label: t('backlog.import.providerGithub') },
  { value: 'linear' as IssueProvider, label: t('backlog.import.providerLinear') },
])
const allSelected = computed(
  () => importer.importable.value.length > 0 && importer.selectedIssues.value.length === importer.importable.value.length,
)

function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return
  event.stopPropagation()
  emit('close')
}

function restoreFocus(): void {
  previousFocus?.focus()
  previousFocus = null
}

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) {
      window.removeEventListener('keydown', onKeydown)
      restoreFocus()
      return
    }
    previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
    window.addEventListener('keydown', onKeydown)
    await nextTick()
    dialogRef.value?.focus()
    await importer.open()
  },
)

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  restoreFocus()
})
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @mousedown.self="emit('close')">
      <div
        ref="dialogRef"
        role="dialog"
        aria-modal="true"
        :aria-label="t('backlog.import.title')"
        tabindex="-1"
        class="flex max-h-[80vh] w-full max-w-2xl flex-col gap-3 rounded-md border border-line bg-surface p-5 shadow-paper outline-none"
        data-testid="import-issues-dialog"
      >
        <header class="flex items-center justify-between gap-3">
          <h2 class="text-balance text-card-title font-semibold text-ink">{{ t('backlog.import.title') }}</h2>
          <UiCloseButton @press="emit('close')" />
        </header>
        <p class="text-tiny text-muted">{{ t('backlog.import.hint') }}</p>

        <UiSegmented
          :model-value="importer.provider.value"
          :options="providerOptions"
          :label="t('backlog.import.providerLabel')"
          @update:model-value="importer.chooseProvider"
        />

        <form class="flex gap-2" @submit.prevent="importer.refresh()">
          <input
            v-model="importer.search.value"
            type="search"
            :placeholder="t('backlog.import.searchPlaceholder')"
            :aria-label="t('backlog.import.searchPlaceholder')"
            :class="SEARCH_CLASSES"
            data-testid="import-issues-search"
          />
          <UiButton variant="quiet" size="sm" :disabled="importer.loading.value" @press="importer.refresh()">
            {{ t('backlog.import.search') }}
          </UiButton>
        </form>

        <div class="min-h-40 flex-1 overflow-y-auto pr-1">
          <p v-if="importer.error.value" class="text-tiny text-danger" role="alert">{{ importer.error.value }}</p>
          <LinearKeyField
            v-else-if="importer.unavailable.value === 'needsLinearKey'"
            :configured="false"
            :env="importer.status.value?.linearKeyEnv ?? ''"
            @changed="importer.open()"
          />
          <p v-else-if="importer.unavailable.value" class="text-caption text-muted" data-testid="import-issues-unavailable">
            {{ t(`backlog.import.${importer.unavailable.value}`) }}
          </p>
          <UiSkeleton v-else-if="importer.loading.value" class="h-24 w-full" />
          <UiEmpty v-else-if="importer.entries.value.length === 0" :title="t('backlog.import.empty')" />
          <ul v-else class="flex flex-col gap-1.5">
            <li
              v-for="issue in importer.entries.value"
              :key="issueSelectionKey(issue)"
              class="flex items-start gap-2 rounded-md border border-line bg-paper px-3 py-2"
              :data-issue="issueSelectionKey(issue)"
            >
              <input
                type="checkbox"
                class="mt-0.5 size-3.5 cursor-pointer accent-accent disabled:cursor-not-allowed"
                :checked="issue.cardId !== null || importer.selected.value.has(issueSelectionKey(issue))"
                :disabled="issue.cardId !== null"
                :aria-label="issue.title"
                data-testid="import-issue-check"
                @change="importer.toggle(issue)"
              />
              <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                <span class="truncate text-label font-medium text-ink">
                  <span class="font-mono text-tiny text-muted">{{ issue.provider === 'github' ? `#${issue.key}` : issue.key }}</span>
                  {{ issue.title }}
                </span>
                <span class="flex flex-wrap gap-1">
                  <span v-if="issue.cardId" :class="LABEL_CLASSES">{{ t('backlog.import.imported', { card: issue.cardId }) }}</span>
                  <span v-for="label in issue.labels" :key="label" :class="LABEL_CLASSES">{{ label }}</span>
                </span>
              </div>
            </li>
          </ul>
        </div>

        <p v-if="importer.report.value" class="text-tiny text-muted" role="status" data-testid="import-issues-report">
          {{
            t('backlog.import.report', {
              created: importer.report.value.created.length,
              skipped: importer.report.value.skipped.length,
              failed: importer.report.value.failed.length,
            })
          }}
        </p>

        <footer class="flex items-center justify-between gap-3">
          <label class="flex cursor-pointer items-center gap-2 text-small text-ink">
            <input
              type="checkbox"
              class="size-3.5 cursor-pointer accent-accent"
              :checked="allSelected"
              :disabled="importer.importable.value.length === 0"
              data-testid="import-issues-all"
              @change="importer.toggleAll()"
            />
            <span>{{ t('backlog.import.selectAll') }}</span>
          </label>
          <UiButton
            variant="primary"
            size="lg"
            :disabled="importer.selectedIssues.value.length === 0 || importer.importing.value"
            data-testid="import-issues-submit"
            @press="importer.importSelected()"
          >
            {{
              importer.importing.value
                ? t('backlog.import.importing')
                : t('backlog.import.submit', { count: importer.selectedIssues.value.length })
            }}
          </UiButton>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
