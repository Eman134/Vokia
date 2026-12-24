<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowUp } from 'lucide-vue-next'
import { useNavigation } from '../../shell/useNavigation'
import { type ExecutionMode } from '../permissions/executionModes'
import { useActiveExecutionThread } from '../permissions/useActiveExecutionThread'
import { useExecutionMode } from '../permissions/useExecutionMode'
import ProjectContextPicker from '../projects/ProjectContextPicker.vue'
import { useProjects } from '../projects/useProjects'
import GitRefPicker, { type SelectedGitRef } from '../workHub/ephemeral/GitRefPicker.vue'
import RoomExecutionModePicker from '../workHub/ephemeral/RoomExecutionModePicker.vue'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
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
import ComposerCard from './composer/ComposerCard.vue'
import HighlightSegments from './composer/HighlightSegments.vue'
import RecipientPicker from './composer/RecipientPicker.vue'
import DropPreview from './conversationComposer/DropPreview.vue'
import FileMentionMenu from './conversationComposer/FileMentionMenu.vue'
import PendingQuoteMention from './PendingQuoteMention.vue'
import TaskCommandMenu from './conversationComposer/TaskCommandMenu.vue'
import TriageTargetSelect from './conversationComposer/TriageTargetSelect.vue'
import { useConversationField } from './conversationComposer/useConversationField'
import { useTriageTarget } from './conversationComposer/useTriageTarget'
import MentionMenu from './MentionMenu.vue'
import { screenDestination } from './screenRecipient'
import { parseBtwTarget, parseLocalCommand } from './slashCommands'
import TaskMentionMenu from './TaskMentionMenu.vue'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'
import { useThreads } from './useThreads'
import { useShellLayout } from '../../shell/useShellLayout'
import type { TaskCardSnapshot } from './taskCard/taskCardApi'
import ActionBar from './ActionBar.vue'
import { useBarPlacement } from './bar/useBarPlacement'
import VokiaDecisionBadge from './VokiaDecisionBadge.vue'

const props = defineProps<{
  stepsCard?: TaskCardSnapshot | null
}>()

const FOOTER_CLASSES = 'flex shrink-0 flex-col items-center gap-1.5 bg-paper px-4 pb-3 pt-1.5'
const PILL_DRAG_OVER_CLASSES = 'border-dashed! border-ink-pen! bg-accent-soft/35! ring-2 ring-ink-pen/30'
const PILL_DROP_TARGET_CLASSES = 'border-dashed! border-accent/60! bg-accent-soft/15!'
const FIELD_WRAP_CLASSES = 'relative w-full min-w-0 overflow-hidden'
const FIELD_TEXT_CLASSES = 'py-0.5 px-1 font-sans text-body leading-5 [overflow-wrap:break-word]'
const FIELD_BASE_CLASSES = `relative block field-sizing-content min-h-9 w-full min-w-0 resize-none border-0 bg-transparent ${FIELD_TEXT_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES} text-transparent caret-ink outline-none placeholder:text-faint selection:bg-accent/25 selection:text-transparent`
const FIELD_CLASSES = `${FIELD_BASE_CLASSES} max-h-36`
const FIELD_EXPANDED_CLASSES = `${FIELD_BASE_CLASSES} max-h-48`
const MIRROR_CLASSES = `pointer-events-none absolute inset-0 z-10 overflow-hidden whitespace-pre-wrap ${FIELD_TEXT_CLASSES}`
const MENU_CLASSES = 'bottom-full mb-1.5'
const SEND_CLASSES = 'inline-flex size-7.5 shrink-0 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40'

const { t } = useI18n()
const feed = useFeed()
const roster = useRoster()
const channels = useChannels()
const threads = useThreads()
const navigation = useNavigation()
const shellLayout = useShellLayout()
const { overPrototype } = useBarPlacement()
const projects = useProjects()
const composer = useConversationField()
const { draft, menus, recipient, voice, inline, fileTrigger, taskCommand, drop } = composer
const triage = useTriageTarget()
const agentPickerOpen = ref(false)
const promptModalOpen = ref(false)
const executionModeStore = useExecutionMode()
const activeThread = useActiveExecutionThread()
const selectedRef = ref<SelectedGitRef | null>(null)
const executionMode = computed<ExecutionMode>({
  get: () => executionModeStore.modeForThread(activeThread.threadKey.value, projects.selected?.id ?? null),
  set: (next) => {
    if (activeThread.threadKey.value) {
      executionModeStore.setForThread(activeThread.threadKey.value, next, projects.selected?.id ?? null)
    }
  },
})

function onProjectSelect(projectId: number | null): void {
  if (projectId !== null) {
    void projects.select(projectId)
  }
}
const expanded = computed(() => wantsExpandedComposer(draft.value))
const threadDone = computed(() => composer.isThreadDone.value)
const rosterOrder = computed(() => roster.agents.map((profile) => profile.id))
const placeholder = computed(() =>
  threadDone.value
    ? t('team.composer.threadCompletedPlaceholder')
    : 'Pergunte qualquer coisa. @ arquivos, / comandos',
)
// O corretor do navegador sublinharia o rótulo dos chips.
const hasChips = computed(() => composer.highlight.value.some((segment) => segment.kind !== 'text'))
const canSend = computed(() => {
  const hasContent = draft.value.trim() !== '' || composer.attachments.attachments.value.length > 0
  return hasContent && !composer.locked.value && !composer.attachments.saving.value
})
const pillClasses = computed(() => [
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
    navigation.conversationOpen,
    feed.screen,
    channels.channels,
    rosterOrder.value,
    parsed.agentId,
    threads.screenAssignee,
  )
  if (!dest.to) return null
  return t('team.btw.targetHint', { agent: agentName(dest.to) })
})
</script>

<template>
  <div :class="FOOTER_CLASSES" data-testid="conversation-composer">
    <slot name="top" />
    <ActionBar v-if="shellLayout.showActionBar && !overPrototype" docked :steps-card="props.stepsCard" />
    <VokiaDecisionBadge :text="draft" />
    <p v-if="btwTargetHint" class="text-tiny text-muted" data-testid="btw-target-hint">
      {{ btwTargetHint }}
    </p>
    <PendingQuoteMention />
    <TriageTargetSelect
      v-if="feed.screen.kind === 'triage' && triage.items.value.length > 0"
      :items="triage.items.value"
      :selected-id="triage.selected.value?.id ?? ''"
      @select="triage.select"
    />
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
      </template>

      <template #chips>
        <DropPreview v-if="drop.showDropTarget.value" :over="drop.isDragOver.value" :label="drop.draggingLabel.value" :icon="drop.draggingIcon.value" />
        <AttachmentChips
          v-if="inline.leading.value.length > 0 || composer.attachments.saving.value"
          :attachments="inline.leading.value"
          :saving="composer.attachments.saving.value"
          :transcribing-id="voice.transcribingId.value"
          @remove="composer.attachments.remove($event)"
          @transcribe="void voice.transcribeAttachment($event)"
        />
      </template>

      <template #field>
        <div :class="FIELD_WRAP_CLASSES">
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
            :spellcheck="!hasChips"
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
      </template>

      <template #left>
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
        <ExpandEditorButton v-if="expanded" data-testid="conversation-composer-expand" @press="promptModalOpen = true" />
      </template>

      <template #right>
        <MicrophoneButton
          :state="voice.voice.state.value"
          :elapsed-seconds="voice.voice.elapsedSeconds.value"
          :needs-setup="voice.voice.needsSetup.value"
          :no-signal="voice.voice.noSignal.value"
          :error="voice.voice.error.value"
          :disabled="threadDone"
          test-id="conversation-composer-mic"
          @toggle="void voice.toggleMicrophone()"
          @setup-complete="void voice.toggleMicrophone()"
          @dismiss-setup="voice.voice.needsSetup.value = false"
        />
        <button
          type="button"
          :class="SEND_CLASSES"
          :aria-label="t('team.composer.sendLabel')"
          :title="t('team.composer.sendLabel')"
          :disabled="!canSend"
          @click="composer.submit"
        >
          <ArrowUp class="size-3.5 shrink-0" />
        </button>
      </template>

      <template #meta>
        <div class="flex flex-wrap items-center justify-between gap-2 px-1 text-tiny text-muted">
          <ProjectContextPicker
            :model-value="projects.selected?.id ?? null"
            :allow-none="false"
            data-testid="conversation-composer-project"
            @update:model-value="onProjectSelect"
          />

          <div class="flex min-w-0 flex-wrap items-center gap-1.5">
            <GitRefPicker
              v-model="selectedRef"
              :project-id="projects.selected?.id ?? null"
            />
            <RoomExecutionModePicker
              v-model="executionMode"
              :project-id="projects.selected?.id ?? null"
              :thread-key="activeThread.threadKey.value"
            />
          </div>
        </div>
      </template>
    </ComposerCard>
    <PromptEditorModal v-model:draft="draft" :open="promptModalOpen" @close="closePromptModal" @submit="submitFromModal" />
    <UiImageViewer
      :src="inline.expanded.value ? (inline.previews.value[inline.expanded.value.path] ?? null) : null"
      :alt="inline.expanded.value?.name ?? ''"
      @close="inline.expanded.value = null"
    />
  </div>
</template>
