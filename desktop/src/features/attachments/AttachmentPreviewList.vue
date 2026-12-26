<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Archive, Check } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import UiImageViewer from '../../ui/UiImageViewer.vue'
import type { Attachment } from './attachmentBlock'
import { attachmentIcon } from './attachmentIcons'
import { useAttachmentPreviews } from './useAttachmentPreviews'
import { attachmentProjectId, useSaveAttachmentArtifact } from './useSaveAttachmentArtifact'

const props = withDefaults(
  defineProps<{
    attachments: Attachment[]
    compact?: boolean
    align?: 'start' | 'end'
    requirePreview?: boolean
    savable?: boolean
  }>(),
  {
    compact: false,
    align: 'start',
    requirePreview: false,
    savable: false,
  },
)

const LIST_BASE_CLASSES = 'flex flex-wrap gap-1.5'
const ITEM_DEFAULT_CLASSES =
  'flex min-w-0 max-w-full items-center gap-2 rounded-md border border-line bg-surface px-2.5 py-1.5 text-caption'
const ITEM_COMPACT_CLASSES =
  'flex min-w-0 max-w-full items-center gap-1.5 rounded-sm border border-line bg-surface-2 px-1.5 py-1 text-meta'
const THUMB_DEFAULT_CLASSES = 'size-10 shrink-0 rounded-sm border border-line object-cover bg-surface-2'
const THUMB_COMPACT_CLASSES = 'size-7 shrink-0 rounded-sm border border-line object-cover bg-surface-2'
const THUMB_BUTTON_CLASSES = `shrink-0 cursor-zoom-in rounded-sm ${INK_FOCUS_CLASSES}`
const SAVE_BUTTON_CLASSES = `inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`
const EXPAND_LABEL_PREFIX = 'Ampliar'

const { t } = useI18n()
const { savedPaths, savingPath, save } = useSaveAttachmentArtifact()
const { previews, expanded } = useAttachmentPreviews(() => props.attachments)
const visibleAttachments = computed(() =>
  props.requirePreview
    ? props.attachments.filter((attachment) => Boolean(previews.value[attachment.path]))
    : props.attachments,
)
</script>

<template>
  <ul
    v-if="visibleAttachments.length > 0"
    :class="[LIST_BASE_CLASSES, align === 'end' ? 'justify-end' : 'justify-start']"
  >
    <li
      v-for="attachment in visibleAttachments"
      :key="attachment.path"
      :title="attachment.size ? `${attachment.name} (${attachment.size})` : attachment.name"
      :data-attachment-name="attachment.name"
      :class="[
        compact ? ITEM_COMPACT_CLASSES : ITEM_DEFAULT_CLASSES,
        previews[attachment.path] ? 'cursor-zoom-in transition-colors hover:bg-hover' : '',
      ]"
      @click="previews[attachment.path] && (expanded = attachment)"
    >
      <button
        v-if="previews[attachment.path]"
        type="button"
        :class="THUMB_BUTTON_CLASSES"
        :aria-label="`${EXPAND_LABEL_PREFIX} ${attachment.name}`"
        data-testid="attachment-expand"
        @click.stop="expanded = attachment"
      >
        <img
          :src="previews[attachment.path]"
          :alt="attachment.name"
          :class="compact ? THUMB_COMPACT_CLASSES : THUMB_DEFAULT_CLASSES"
        />
      </button>
      <UiIcon
        v-else
        :icon="attachmentIcon(attachment.name)"
        :class="compact ? 'size-3.5 shrink-0 text-muted' : 'size-4 shrink-0 text-muted'"
      />
      <div class="flex min-w-0 flex-col">
        <span class="truncate font-semibold text-ink">{{ attachment.name }}</span>
        <span v-if="!compact && attachment.size" class="shrink-0 text-muted">
          {{ attachment.label }} · {{ attachment.size }}
        </span>
      </div>
      <span
        v-if="savable && savedPaths.has(attachment.path)"
        role="img"
        class="inline-flex size-6 shrink-0 items-center justify-center text-ok"
        :aria-label="t('artifacts.cardPreview.savedInArtifacts')"
        :title="t('artifacts.cardPreview.savedInArtifacts')"
        data-testid="attachment-saved-artifact"
      >
        <UiIcon :icon="Check" :size="14" />
      </span>
      <button
        v-else-if="savable && attachmentProjectId(attachment.path) !== null"
        type="button"
        :class="SAVE_BUTTON_CLASSES"
        :disabled="savingPath !== null"
        :aria-label="t('artifacts.cardPreview.saveToArtifacts')"
        :title="t('artifacts.cardPreview.saveToArtifacts')"
        data-testid="attachment-save-artifact"
        @click.stop="void save(attachment)"
      >
        <UiIcon :icon="Archive" :size="14" />
      </button>
    </li>
    <!-- Dentro da ul para manter raiz única: os pais passam class e data-testid; o Teleport só deixa âncoras aqui. -->
    <UiImageViewer
      :src="expanded ? (previews[expanded.path] ?? null) : null"
      :alt="expanded?.name ?? ''"
      @close="expanded = null"
    />
  </ul>
</template>
