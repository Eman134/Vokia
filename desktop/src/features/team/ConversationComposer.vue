<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiImageViewer from '../../ui/UiImageViewer.vue'
import AttachmentChips from '../attachments/AttachmentChips.vue'
import MicrophoneButton from '../transcription/MicrophoneButton.vue'
import { useChannels } from '../channels/useChannels'
import { agentName } from './agents'
import ExpandEditorButton from './bar/ExpandEditorButton.vue'
import { wantsExpandedComposer } from './bar/expandedDraft'
import PromptEditorModal from './bar/PromptEditorModal.vue'
import CommandMenu from './CommandMenu.vue'
import AttachFilesButton from './composer/AttachFilesButton.vue'
import HighlightSegments from './composer/HighlightSegments.vue'
import RecipientPicker from './composer/RecipientPicker.vue'
import CommandChips from './conversationComposer/CommandChips.vue'
import DropPreview from './conversationComposer/DropPreview.vue'
import FileMentionMenu from './conversationComposer/FileMentionMenu.vue'
import QuotePreview from './conversationComposer/QuotePreview.vue'
import TaskCommandMenu from './conversationComposer/TaskCommandMenu.vue'
import TriageTargetSelect from './conversationComposer/TriageTargetSelect.vue'
import { useConversationField } from './conversationComposer/useConversationField'
import { useTriageTarget } from './conversationComposer/useTriageTarget'
import MentionMenu from './MentionMenu.vue'
import { screenDestination, screenPlaceholder } from './screenRecipient'
import { COMMAND_TRIGGER, parseBtwTarget, parseLocalCommand } from './slashCommands'
import TaskMentionMenu from './TaskMentionMenu.vue'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'
import { useThreads } from './useThreads'
import VokiaDecisionBadge from './VokiaDecisionBadge.vue'

const FOOTER_CLASSES = 'flex shrink-0 flex-col gap-1.5 border-t border-line bg-paper px-4 py-2.5'
// Mesma pílula da ActionBar: o clipe e o @ moram dentro dela, à esquerda, e o campo não tem borda própria.
// Raio fixo em vez de rounded-full: com o campo crescendo em linhas, o raio "full" acompanharia a altura e cortaria o texto nos cantos.
const PILL_BASE_CLASSES = 'flex min-h-8.5 min-w-0 flex-1 bg-surface-2 focus-within:outline-2 focus-within:outline-solid focus-within:outline-ink'
const PILL_CLASSES = `${PILL_BASE_CLASSES} items-center rounded-[17px] pl-1.5`
const PILL_EXPANDED_CLASSES = `${PILL_BASE_CLASSES} flex-wrap items-center gap-y-1 rounded-[20px] px-1.5 py-1.5`
const PILL_DRAG_OVER_CLASSES = 'border-dashed border-ink-pen bg-accent-soft/35 ring-2 ring-ink-pen/30'
const PILL_DROP_TARGET_CLASSES = 'border-dashed border-accent/60 bg-accent-soft/15'
const FIELD_WRAP_CLASSES = 'relative min-w-0 flex-1 overflow-hidden'
const FIELD_WRAP_EXPANDED_CLASSES = 'relative order-first min-w-0 basis-full overflow-hidden'
const FIELD_TEXT_CLASSES = 'py-1.5 pl-2 pr-3.5 font-sans text-label leading-5 [overflow-wrap:break-word]'
const FIELD_BASE_CLASSES = `relative block field-sizing-content min-h-8 w-full min-w-0 resize-none border-0 bg-transparent ${FIELD_TEXT_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES} text-transparent caret-ink outline-none placeholder:text-muted selection:bg-accent/25 selection:text-transparent`
const FIELD_CLASSES = `${FIELD_BASE_CLASSES} max-h-28`
const FIELD_EXPANDED_CLASSES = `${FIELD_BASE_CLASSES} max-h-44`
const MIRROR_CLASSES = `pointer-events-none absolute inset-0 z-10 overflow-hidden whitespace-pre-wrap ${FIELD_TEXT_CLASSES}`
const MENU_CLASSES = 'bottom-full mb-1.5'
const SEND_CLASSES = 'size-9 shrink-0 rounded-full px-0!'

const { t } = useI18n()
const feed = useFeed()
const roster = useRoster()
const channels = useChannels()
const threads = useThreads()
const navigation = useNavigation()
const composer = useConversationField()
const { draft, menus, recipient, voice, inline, fileTrigger, taskCommand, drop } = composer
const triage = useTriageTarget()
const agentPickerOpen = ref(false)
const promptModalOpen = ref(false)
const expanded = computed(() => wantsExpandedComposer(draft.value))
const threadDone = computed(() => composer.isThreadDone.value)
const rosterOrder = computed(() => roster.agents.map((profile) => profile.id))
const activeThread = computed(() => (feed.screen.kind === 'thread' ? threads.find(feed.screen.itemId) : undefined))
const placeholder = computed(() =>
  threadDone.value
    ? t('team.composer.threadCompletedPlaceholder')
    : (screenPlaceholder(
        navigation.page,
        feed.screen,
        agentName,
        channels.channels,
        rosterOrder.value,
        activeThread.value?.title,
        triage.target.value,
        threads.screenAssignee,
      ) ?? t('team.composer.fallbackPlaceholder')),
)
const canSend = computed(() => {
  const hasContent = draft.value.trim() !== '' || composer.attachments.attachments.value.length > 0
  return hasContent && !composer.locked.value && !composer.attachments.saving.value
})
const pillClasses = computed(() => [
  'relative transition-all',
  expanded.value ? PILL_EXPANDED_CLASSES : PILL_CLASSES,
  drop.isDragOver.value ? PILL_DRAG_OVER_CLASSES : drop.showDropTarget.value ? PILL_DROP_TARGET_CLASSES : '',
])

function closePromptModal(): void {
  promptModalOpen.value = false
  void composer.placeCaret(draft.value.length)
}

function submitFromModal(): void {
  promptModalOpen.value = false
  void composer.submit()
}

const btwTargetHint = computed(() => {
  const local = parseLocalCommand(draft.value)
  if (local?.action !== 'btw') return null
  const parsed = parseBtwTarget(local.arg, roster.agents)
  const dest = screenDestination(
    navigation.page,
    feed.screen,
    channels.channels,
    rosterOrder.value,
    parsed.agentId,
    threads.screenAssignee,
  )
  if (!dest.to) return null
  return t('team.btw.targetHint', { agent: agentName(dest.to) })
})

async function useChip(id: string): Promise<void> {
  const suffix = id === 'btw' && feed.screen.kind !== 'agent' ? ' @' : ' '
  draft.value = `${COMMAND_TRIGGER}${id}${suffix}`
  await composer.placeCaret(draft.value.length)
}
</script>

<template>
  <div :class="FOOTER_CLASSES" data-testid="conversation-composer">
    <slot name="top" />
    <VokiaDecisionBadge :text="draft" />
    <p v-if="btwTargetHint" class="text-tiny text-muted" data-testid="btw-target-hint">
      {{ btwTargetHint }}
    </p>
    <QuotePreview />
    <CommandChips v-if="!threadDone" @use="useChip" />
    <TriageTargetSelect
      v-if="feed.screen.kind === 'triage' && triage.items.value.length > 0"
      :items="triage.items.value"
      :selected-id="triage.selected.value?.id ?? ''"
      @select="triage.select"
    />
    <div class="relative flex items-end gap-2">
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
        v-else-if="!taskCommand.match.value && menus.menuOpen.value && menus.menuKind.value === 'command'"
        :id="menus.listboxId"
        :commands="menus.commandMatches.value"
        :active-index="menus.highlightedIndex.value"
        :left="0"
        :class="MENU_CLASSES"
        @choose="menus.chooseCommand"
      />
      <FileMentionMenu v-else-if="fileTrigger.match.value !== null" :paths="fileTrigger.matches.value" @choose="fileTrigger.choose" />
      <TaskCommandMenu
        v-if="taskCommand.match.value && taskCommand.match.value.items.length > 0"
        :items="taskCommand.match.value.items"
        @select="taskCommand.select"
      />
      <div data-composer-drop-zone :class="pillClasses" @dragover.prevent="drop.onDragOver" @dragleave="drop.onDragLeave" @drop.prevent="drop.onDrop">
        <DropPreview v-if="drop.showDropTarget.value" :over="drop.isDragOver.value" :label="drop.draggingLabel.value" :icon="drop.draggingIcon.value" />
        <AttachFilesButton
          icon-class="size-4"
          :disabled="composer.attachments.saving.value || threadDone"
          data-testid="conversation-composer-attach"
          @press="composer.attachments.pickFiles()"
        />
        <RecipientPicker
          v-if="roster.agents.length > 0"
          v-model:open="agentPickerOpen"
          :selected="recipient.selected.value"
          :counts="recipient.queuedCounts.value"
          :count-label="recipient.queueCountLabel"
          :disabled="composer.locked.value"
          :title="recipient.tooltip.value"
          test-id="conversation-agent-picker"
          @select="recipient.pick"
        />
        <AttachmentChips
          :attachments="inline.leading.value"
          :saving="composer.attachments.saving.value"
          :transcribing-id="voice.transcribingId.value"
          class="max-w-[45%]"
          @remove="composer.attachments.remove($event)"
          @transcribe="void voice.transcribeAttachment($event)"
        />
        <div :class="expanded ? FIELD_WRAP_EXPANDED_CLASSES : FIELD_WRAP_CLASSES">
          <div :ref="composer.mirror" aria-hidden="true" :class="MIRROR_CLASSES">
            <HighlightSegments
              :segments="composer.highlight.value"
              :live-words="voice.voice.liveWords.value"
              :space-before-live="voice.needsSpaceBeforeLive.value"
              :preview-src-of="inline.previewSrcOf"
              @expand="inline.expand"
              @remove="inline.removeInline"
            />
          </div>
          <textarea
            :ref="composer.field"
            v-model="draft"
            rows="1"
            role="combobox"
            aria-autocomplete="list"
            :aria-expanded="menus.menuOpen.value"
            :aria-controls="menus.menuOpen.value && menus.menuCount.value > 0 ? menus.listboxId : undefined"
            :aria-activedescendant="menus.activeOptionId.value"
            :aria-label="t('team.composer.fieldLabel')"
            :placeholder="voice.voice.liveWords.value.length > 0 ? '' : placeholder"
            :disabled="threadDone"
            :class="[expanded ? FIELD_EXPANDED_CLASSES : FIELD_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-60']"
            data-testid="conversation-composer-field"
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
        <MicrophoneButton
          :state="voice.voice.state.value"
          :elapsed-seconds="voice.voice.elapsedSeconds.value"
          :needs-setup="voice.voice.needsSetup.value"
          :error="voice.voice.error.value"
          :disabled="threadDone"
          test-id="conversation-composer-mic"
          @toggle="void voice.toggleMicrophone()"
          @setup-complete="void voice.toggleMicrophone()"
          @dismiss-setup="voice.voice.needsSetup.value = false"
        />
        <ExpandEditorButton v-if="expanded" data-testid="conversation-composer-expand" @press="promptModalOpen = true" />
      </div>
      <UiButton
        variant="primary"
        size="lg"
        :class="SEND_CLASSES"
        :aria-label="t('team.composer.sendLabel')"
        :title="t('team.composer.sendLabel')"
        :disabled="!canSend"
        @press="composer.submit"
      >
        <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3.5 10.2c4.2-.2 8.4-.1 12.6-.2" />
          <path d="M11.8 5.2c1.6 1.7 3.1 3.3 4.7 4.8-1.6 1.6-3.2 3.2-4.8 4.8" />
        </svg>
      </UiButton>
    </div>
    <PromptEditorModal v-model:draft="draft" :open="promptModalOpen" @close="closePromptModal" @submit="submitFromModal" />
    <UiImageViewer
      :src="inline.expanded.value ? (inline.previews.value[inline.expanded.value.path] ?? null) : null"
      :alt="inline.expanded.value?.name ?? ''"
      @close="inline.expanded.value = null"
    />
  </div>
</template>
