<script setup lang="ts">
import { FileDiff, MessageSquarePlus, WrapText } from 'lucide-vue-next'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiEmpty from '../../../ui/UiEmpty.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { DIFF_LINE_CLASSES, DIFF_LINE_SIGN } from './diffStyle'
import type { DiffPageState } from './useDiffPage'

const LINE_NUMBER_CLASSES = 'w-10 shrink-0 select-none border-r border-line/40 px-1.5 text-right text-tiny text-faint tabular-nums'

const props = defineProps<{ page: DiffPageState; flush?: boolean }>()
const { t } = useI18n()
const { viewer, changes, history, tab, review } = props.page
const wrapLines = ref(false)
</script>

<template>
  <section
    :class="
      flush
        ? 'flex min-h-0 min-w-0 flex-col overflow-hidden bg-surface'
        : 'flex min-h-0 min-w-0 flex-col overflow-hidden rounded-md border border-line bg-surface'
    "
  >
    <div class="flex items-center justify-between gap-2 border-b border-line px-3 py-1.5">
      <div class="flex min-w-0 items-center gap-2">
        <UiIcon :icon="FileDiff" :size="14" class="shrink-0 text-muted" />
        <span class="truncate font-mono text-caption text-ink">
          {{ tab === 'history' ? (history.selectedFile.value ?? '') : (changes.selectedEntry.value?.path ?? '') }}
        </span>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <span v-if="changes.selectedEntry.value" class="hidden text-tiny text-faint @lg/page:inline">{{ t('diffPage.clickLineHint') }}</span>
        <UiTooltip :text="t('diffPage.toggleWrap')">
          <button
            type="button"
            class="grid size-6 cursor-pointer place-items-center rounded-sm transition-colors"
            :class="[INK_FOCUS_CLASSES, wrapLines ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-surface-2 hover:text-ink']"
            :aria-pressed="wrapLines"
            :aria-label="t('diffPage.toggleWrap')"
            @click="wrapLines = !wrapLines"
          >
            <UiIcon :icon="WrapText" :size="13" />
          </button>
        </UiTooltip>
      </div>
    </div>

    <div v-if="viewer.loading.value" class="p-4 text-small text-muted">{{ t('diffPage.loadingDiff') }}</div>
    <div v-else-if="viewer.error.value" role="alert" class="m-4 rounded-md border border-danger/40 bg-danger/10 p-3 text-small text-danger">{{ viewer.error.value }}</div>
    <div v-else-if="viewer.lines.value.length === 0" class="flex flex-1 items-center justify-center p-4">
      <UiEmpty :title="t('diffPage.noTextDiff')" />
    </div>
    <div v-else class="min-h-0 flex-1 overflow-auto font-mono text-small">
      <div :class="wrapLines ? 'w-full' : 'min-w-full w-max'">
        <div
          v-for="(line, index) in viewer.lines.value"
          :key="index"
          :class="['group flex items-stretch border-b border-line/30 leading-6', DIFF_LINE_CLASSES[line.kind], line.kind !== 'hunk' && 'cursor-pointer hover:brightness-95']"
          @click="review.start(line)"
        >
          <span :class="LINE_NUMBER_CLASSES">{{ line.oldLine ?? '' }}</span>
          <span :class="LINE_NUMBER_CLASSES">{{ line.newLine ?? '' }}</span>
          <span class="w-5 shrink-0 select-none text-center">{{ DIFF_LINE_SIGN[line.kind] }}</span>
          <span :class="['min-w-0 flex-1 px-2', wrapLines ? 'whitespace-pre-wrap break-all' : 'whitespace-pre']">{{ line.text }}</span>
          <span v-if="line.kind !== 'hunk'" class="mr-2 hidden shrink-0 items-center text-accent group-hover:flex" :title="t('diffPage.commentLine')">
            <UiIcon :icon="MessageSquarePlus" :size="13" />
          </span>
        </div>
      </div>
    </div>

    <div v-if="review.line.value" class="flex flex-col gap-2 border-t border-line bg-surface-2 p-3">
      <div class="flex items-center justify-between text-caption text-muted">
        <span>{{ t('diffPage.commentingAt', { line: review.line.value.newLine ?? review.line.value.oldLine ?? '?' }) }}</span>
        <button type="button" class="cursor-pointer text-tiny text-faint hover:text-ink" @click="review.cancel">{{ t('diffPage.cancel') }}</button>
      </div>
      <div class="flex gap-2">
        <input
          v-model="review.text.value"
          type="text"
          class="min-w-0 flex-1 rounded-sm border border-line bg-surface px-2.5 py-1.5 text-control text-ink outline-none focus:border-accent"
          :placeholder="t('diffPage.commentPlaceholder')"
          @keydown.enter="review.send"
        />
        <UiButton variant="primary" size="sm" :disabled="!review.text.value.trim()" @press="review.send">{{ t('diffPage.sendToAgent') }}</UiButton>
      </div>
    </div>
  </section>
</template>
