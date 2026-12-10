<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useProjects } from '../projects/useProjects'
import { TASKS_COPY } from './tasksPageCopy'
import { trapFocus } from './dialogFocus'
import { useBacklog } from './useBacklog'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'relative border border-line w-105 max-w-full rounded-md bg-surface shadow-paper'
// O backdrop tem p-4 (2rem no total): o diálogo rola por dentro em vez de passar da janela.
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col gap-3 overflow-y-auto p-5'
const TITLE_FIELD_SELECTOR = 'input'
const DESCRIPTION_ROWS = 4
const LABEL_CLASSES = 'text-label font-medium text-muted'
const CONTROL_CLASSES =
  `w-full min-w-0 rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const navigation = useNavigation()
const backlog = useBacklog()
const projects = useProjects()
const openThreadAfter = ref(false)
const titleId = useId()
const fieldTitleId = useId()
const descriptionId = useId()
const dialog = ref<HTMLElement>()
let previousFocus: HTMLElement | null = null

const draft = computed(() => backlog.requestDraft)
const isOpen = computed(() => draft.value !== null)
const canSubmit = computed(() => !backlog.creating && (draft.value?.title.trim() ?? '') !== '')

watch(isOpen, async (open) => {
  if (!open) {
    previousFocus?.focus()
    previousFocus = null
    return
  }
  previousFocus ??= document.activeElement instanceof HTMLElement ? document.activeElement : null
  openThreadAfter.value = navigation.page === 'conversas'
  await nextTick()
  dialog.value?.querySelector<HTMLElement>(TITLE_FIELD_SELECTOR)?.focus()
})

watch(
  () => projects.selected?.id,
  () => backlog.discardRequest(),
)

async function submit(): Promise<void> {
  if (!canSubmit.value) return
  const shouldOpenThread = openThreadAfter.value
  const created = await backlog.submitRequest({ openThread: shouldOpenThread })
  if (created && shouldOpenThread) {
    navigation.goTo('conversas')
  }
}
</script>

<template>
  <div v-if="draft" :class="OVERLAY_CLASSES" @click.self="backlog.cancelRequest()">
    <div :class="FRAME_CLASSES">
      <UiCloseButton class="absolute right-3 top-3 z-10" @press="backlog.cancelRequest()" />
    <section
      ref="dialog"
      data-testid="new-request-dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      :class="DIALOG_CLASSES"
      @keydown.esc.stop="backlog.cancelRequest()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <b :id="titleId" class="text-control text-ink">{{ TASKS_COPY.newRequestDialogTitle }}</b>
      <p class="rounded-sm border border-line bg-surface-2/60 px-2.5 py-1.5 text-tiny text-muted">
        {{ t('backlog.newRequestFlowHint') }}
      </p>
      <label class="flex flex-col gap-1.5" :for="fieldTitleId">
        <span :class="LABEL_CLASSES">{{ TASKS_COPY.newRequestTitleLabel }}</span>
        <input
          :id="fieldTitleId"
          v-model="draft.title"
          data-testid="new-request-title"
          :placeholder="TASKS_COPY.newRequestTitlePlaceholder"
          :class="[CONTROL_CLASSES, 'h-9']"
          @keydown.enter="submit"
        />
      </label>
      <label class="flex flex-col gap-1.5" :for="descriptionId">
        <span :class="LABEL_CLASSES">{{ TASKS_COPY.newRequestDescriptionLabel }}</span>
        <textarea
          :id="descriptionId"
          v-model="draft.description"
          data-testid="new-request-description"
          :placeholder="TASKS_COPY.newRequestDescriptionPlaceholder"
          :rows="DESCRIPTION_ROWS"
          class="py-2"
          :class="CONTROL_CLASSES"
        />
      </label>
      <label class="flex cursor-pointer items-center gap-2 text-small text-ink">
        <input
          v-model="openThreadAfter"
          type="checkbox"
          data-testid="new-request-open-thread"
          class="size-3.5 cursor-pointer accent-accent"
        />
        <span>{{ t('backlog.openThreadAfterCreate') }}</span>
      </label>
      <div class="flex justify-end gap-2">
        <UiButton
          data-testid="new-request-cancel"
          variant="quiet"
          size="lg"
          :disabled="backlog.creating"
          @press="backlog.cancelRequest()"
        >
          {{ TASKS_COPY.newRequestCancel }}
        </UiButton>
        <UiButton data-testid="new-request-submit" variant="primary" size="lg" :disabled="!canSubmit" @press="submit">
          {{ backlog.creating ? TASKS_COPY.newRequestCreating : TASKS_COPY.newRequestSubmit }}
        </UiButton>
      </div>
    </section>
    </div>
  </div>
</template>
