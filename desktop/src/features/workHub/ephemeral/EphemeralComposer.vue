<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowUp, Clock } from 'lucide-vue-next'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import AttachmentChips from '../../attachments/AttachmentChips.vue'
import type { ExecutionTarget } from '../../permissions/executionTarget'
import ProjectContextPicker from '../../projects/ProjectContextPicker.vue'
import ExpandEditorButton from '../../team/bar/ExpandEditorButton.vue'
import CommandMenu from '../../team/CommandMenu.vue'
import AttachFilesButton from '../../team/composer/AttachFilesButton.vue'
import ComposerCard from '../../team/composer/ComposerCard.vue'
import HighlightSegments from '../../team/composer/HighlightSegments.vue'
import DropPreview from '../../team/conversationComposer/DropPreview.vue'
import FileMentionMenu from '../../team/conversationComposer/FileMentionMenu.vue'
import MentionMenu from '../../team/MentionMenu.vue'
import QueueEditBanner from '../../team/QueueEditBanner.vue'
import QuoteMention from '../../team/QuoteMention.vue'
import TaskMentionMenu from '../../team/TaskMentionMenu.vue'
import MicrophoneButton from '../../transcription/MicrophoneButton.vue'
import type { EphemeralRoom } from './ephemeralApi'
import GitRefPicker from './GitRefPicker.vue'
import type { SelectedGitRef } from './gitRefs'
import { CLEANUP_OPTIONS, isCleanupSelected } from './roomCleanup'
import RoomExecutionModePicker from './RoomExecutionModePicker.vue'
import ThreadTargetPicker from './ThreadTargetPicker.vue'
import type { useEphemeralComposer } from './useEphemeralComposer'
import type { ThreadModelSelection } from './useThreadTargetCatalog'

const props = defineProps<{
  room: EphemeralRoom
  composer: ReturnType<typeof useEphemeralComposer>
  executionTarget: ExecutionTarget
  selectedRef: SelectedGitRef | null
  expanded: boolean
  hasChips: boolean
  canSend: boolean
  placeholder: string
  activeTtlShort: string
  ttlMenuOpen: boolean
  pillClasses: string[]
  compact?: boolean
}>()

const emit = defineEmits<{
  'update:selectedRef': [ref: SelectedGitRef | null]
  'update:ttlMenuOpen': [open: boolean]
  expand: []
  targetSelect: [selection: ThreadModelSelection]
  projectChange: [projectId: number | null]
  selectCleanup: [hours: number | null]
}>()

const FIELD_WRAP_CLASSES = 'relative w-full min-w-0 overflow-hidden'
const FIELD_TEXT_CLASSES = 'font-sans text-body leading-5 [overflow-wrap:break-word]'
const FIELD_SHARED_CLASSES = `relative block field-sizing-content min-h-9 w-full min-w-0 resize-none border-0 bg-transparent ${FIELD_TEXT_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES} text-transparent caret-ink outline-none placeholder:text-faint selection:bg-accent/25 selection:text-transparent`
const FIELD_COLLAPSED_CLASSES = `${FIELD_SHARED_CLASSES} max-h-36`
const FIELD_EXPANDED_CLASSES = `${FIELD_SHARED_CLASSES} max-h-56`
const MIRROR_SHARED_CLASSES = `pointer-events-none absolute inset-0 z-10 overflow-hidden whitespace-pre-wrap ${FIELD_TEXT_CLASSES}`
const MENU_CLASSES = 'bottom-full mb-1.5'

const { t } = useI18n()
const inputEl = ref<HTMLTextAreaElement>()
const mirrorEl = ref<HTMLElement>()
const ttlRootEl = ref<HTMLElement>()
const ttlTriggerEl = ref<HTMLElement>()
const ttlMenu = usePopoverMenu(ttlRootEl, ttlTriggerEl)

watch(
  () => props.ttlMenuOpen,
  (isOpen) => {
    if (ttlMenu.open.value !== isOpen) ttlMenu.open.value = isOpen
  },
  { immediate: true },
)

watch(ttlMenu.open, (isOpen) => {
  if (props.ttlMenuOpen !== isOpen) emit('update:ttlMenuOpen', isOpen)
})

function onSelectCleanup(hours: number | null): void {
  ttlMenu.close()
  emit('selectCleanup', hours)
}

const draft = computed({
  get: () => props.composer.draft.value,
  set: (value: string) => {
    props.composer.draft.value = value
  },
})

const { pendingQuote, attachments, voice, menus, fileTrigger, inline, highlight, drop, providerCommands } = props.composer

defineExpose({ inputEl, mirrorEl })
</script>

<template>
  <ComposerCard
    :card-class="pillClasses"
    @dragover.prevent="drop.onDragOver"
    @dragleave="drop.onDragLeave"
    @drop.prevent="drop.onDrop"
  >
    <template #menus>
      <MentionMenu
        v-if="menus.menuOpen.value && menus.menuKind.value === 'mention'"
        :id="menus.listboxId"
        :items="menus.mentionItems.value"
        :active-index="menus.highlightedIndex.value"
        :left="0"
        :class="MENU_CLASSES"
        @choose="menus.chooseMentionItem"
      />
      <TaskMentionMenu
        v-else-if="menus.menuOpen.value && menus.menuKind.value === 'task'"
        :id="menus.listboxId"
        :tasks="menus.taskMatches.value"
        :active-index="menus.highlightedIndex.value"
        :left="0"
        :class="MENU_CLASSES"
        @choose="menus.chooseMentionTask"
      />
      <CommandMenu
        v-else-if="menus.menuOpen.value && menus.menuKind.value === 'command'"
        :id="menus.listboxId"
        :commands="menus.commandMatches.value"
        :loading="providerCommands.loading.value"
        :error="providerCommands.error.value"
        :active-index="menus.highlightedIndex.value"
        :left="0"
        :class="MENU_CLASSES"
        @choose="menus.chooseCommand"
      />
      <FileMentionMenu
        v-else-if="fileTrigger.match.value !== null"
        :paths="fileTrigger.matches.value"
        @choose="fileTrigger.choose"
      />
    </template>

    <template #chips>
      <QueueEditBanner v-if="composer.editingQueued.value" @cancel="composer.cancelQueueEdit()" />
      <QuoteMention
        v-if="pendingQuote"
        :author="pendingQuote.author"
        :text="pendingQuote.text"
        @remove="pendingQuote = null"
      />
      <DropPreview
        v-if="drop.showDropTarget.value"
        :over="drop.isDragOver.value"
        :label="drop.draggingLabel.value"
        :icon="drop.draggingIcon.value"
      />
      <AttachmentChips
        v-if="inline.leading.value.length > 0 || attachments.saving.value"
        :attachments="inline.leading.value"
        :saving="attachments.saving.value"
        :transcribing-id="voice.transcribingId.value"
        @remove="attachments.remove($event)"
        @transcribe="void voice.transcribeAttachment($event)"
      />
    </template>

    <template #field>
      <div :class="FIELD_WRAP_CLASSES">
        <div ref="mirrorEl" aria-hidden="true" :class="MIRROR_SHARED_CLASSES">
          <HighlightSegments
            :segments="highlight"
            :live-words="voice.voice.liveWords.value"
            :space-before-live="voice.needsSpaceBeforeLive.value"
            :preview-src-of="inline.previewSrcOf"
            @expand="inline.expand"
            @remove="inline.removeInline"
          />
        </div>
        <textarea
          ref="inputEl"
          v-model="draft"
          data-testid="ephemeral-composer-field"
          rows="2"
          :spellcheck="!hasChips"
          :placeholder="voice.voice.liveWords.value.length > 0 ? '' : placeholder"
          :class="expanded ? FIELD_EXPANDED_CLASSES : FIELD_COLLAPSED_CLASSES"
          @keydown="composer.onKeydown"
          @keydown.backspace="inline.onBackspace"
          @input="composer.syncCaret"
          @click="composer.syncCaret"
          @keyup="composer.syncCaret"
          @select="composer.syncCaret"
          @scroll="composer.syncCaret"
          @blur="menus.dismissMenu"
          @paste="inline.onPaste"
        />
      </div>
    </template>

    <template #left>
      <AttachFilesButton
        icon-class="size-4"
        :disabled="attachments.saving.value"
        @press="attachments.pickFiles()"
      />
      <ExpandEditorButton
        v-if="expanded"
        :data-testid="compact ? 'ephemeral-composer-expand' : 'ephemeral-empty-composer-expand'"
        @press="emit('expand')"
      />
      <div ref="ttlRootEl" class="relative flex items-center" @click.stop>
        <button
          ref="ttlTriggerEl"
          type="button"
          :class="[
            'inline-flex cursor-pointer items-center gap-1 rounded-full text-tiny transition-colors',
            compact ? 'h-6.5 px-1.5' : 'h-7 px-2',
            room.isTemporary
              ? 'bg-accent-soft/70 font-medium text-ink'
              : 'text-muted hover:bg-hover hover:text-ink',
          ]"
          :title="room.isTemporary ? t('workHub.autoDeleteAfter', { time: activeTtlShort }) : t('workHub.makeTemporary')"
          :aria-label="t('workHub.autoDeleteLabel')"
          :aria-expanded="ttlMenu.open.value"
          aria-haspopup="menu"
          @click="ttlMenu.toggle()"
        >
          <Clock class="size-3.5" />
          <span v-if="room.isTemporary" class="font-mono text-tiny">{{ activeTtlShort }}</span>
        </button>
        <div
          v-if="ttlMenu.open.value"
          role="menu"
          :aria-label="t('workHub.autoDeleteLabel')"
          class="absolute bottom-full left-0 z-20 mb-1.5 flex w-40 flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
        >
          <button
            v-for="opt in CLEANUP_OPTIONS"
            :key="String(opt.hours)"
            type="button"
            role="menuitemradio"
            :aria-checked="isCleanupSelected(room, opt.hours)"
            :class="[
              'flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny transition-colors',
              isCleanupSelected(room, opt.hours)
                ? SELECTED_ROW_CLASSES
                : 'text-muted hover:bg-hover hover:text-ink',
            ]"
            @click="onSelectCleanup(opt.hours)"
          >
            <span>{{ t(opt.labelKey) }}</span>
            <UiSelectionMark v-if="isCleanupSelected(room, opt.hours)" />
          </button>
        </div>
      </div>
    </template>

    <template #right>
      <ThreadTargetPicker
        :project-id="room.projectId"
        :provider-id="room.providerId"
        :model="room.model"
        :effort="room.reasoningEffort"
        :members="room.members"
        @select="emit('targetSelect', $event)"
      />
      <MicrophoneButton
        :state="voice.voice.state.value"
        :elapsed-seconds="voice.voice.elapsedSeconds.value"
        :needs-setup="voice.voice.needsSetup.value"
        :no-signal="voice.voice.noSignal.value"
        :error="voice.voice.error.value"
        @toggle="void voice.toggleMicrophone()"
        @setup-complete="void voice.toggleMicrophone()"
        @dismiss-setup="voice.voice.needsSetup.value = false"
      />
      <button
        type="button"
        :disabled="!canSend"
        :aria-label="t('team.composer.sendLabel')"
        :class="[
          'inline-flex cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40',
          compact ? 'size-7' : 'size-7.5',
        ]"
        @click="void composer.send()"
      >
        <ArrowUp class="size-3.5" />
      </button>
    </template>

    <template #meta>
      <div class="flex items-center justify-between gap-2 px-1 text-tiny text-muted">
        <ProjectContextPicker
          :model-value="room.projectId"
          allow-none
          @update:model-value="emit('projectChange', $event)"
        />
        <div class="flex items-center gap-1.5">
          <GitRefPicker
            :model-value="selectedRef"
            :project-id="room.projectId"
            @update:model-value="emit('update:selectedRef', $event)"
          />
          <RoomExecutionModePicker
            :project-id="room.projectId"
            :target="executionTarget"
          />
        </div>
      </div>
    </template>
  </ComposerCard>
</template>
