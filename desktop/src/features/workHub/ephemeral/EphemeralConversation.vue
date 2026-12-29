<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjectPages } from '../../../shell/pagesIsland/useProjectPages'
import { useShellLayout } from '../../../shell/useShellLayout'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import UiImageViewer from '../../../ui/UiImageViewer.vue'
import ContextGraphModal from '../../memory/ContextGraphModal.vue'
import { useDecisions } from '../../decisions/useDecisions'
import { roomExecutionTarget } from '../../permissions/executionTarget'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { useProjects } from '../../projects/useProjects'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import BarNoticesSpacer from '../../team/bar/BarNoticesSpacer.vue'
import ActionBar from '../../team/ActionBar.vue'
import { useBarPlacement } from '../../team/bar/useBarPlacement'
import { wantsExpandedComposer } from '../../team/bar/expandedDraft'
import PromptEditorModal from '../../team/bar/PromptEditorModal.vue'
import EmptyFeedGuide from '../../team/conversation/EmptyFeedGuide.vue'
import { useFlow } from '../../team/useFlow'
import { useRoster } from '../../team/useRoster'
import type { EphemeralMessage, EphemeralRoom } from './ephemeralApi'
import EphemeralComposer from './EphemeralComposer.vue'
import EphemeralComposerHeader from './EphemeralComposerHeader.vue'
import EphemeralErrorBanner from './EphemeralErrorBanner.vue'
import { withoutVoiceCall } from '../../team/message/voiceCallBlock'
import EphemeralMessageList from './EphemeralMessageList.vue'
import type { SelectedGitRef } from './GitRefPicker.vue'
import { CLEANUP_OPTIONS, DEFAULT_CLEANUP_HOURS } from './roomCleanup'
import { roomProviderLabel } from './roomTurnTarget'
import { useEphemeral } from './useEphemeral'
import { useEphemeralComposer } from './useEphemeralComposer'
import type { ThreadModelSelection } from './useThreadTargetCatalog'

const props = defineProps<{
  room: EphemeralRoom
}>()

const PILL_DRAG_OVER_CLASSES = 'border-dashed! border-ink-pen! bg-accent-soft/35! ring-2 ring-ink-pen/30'
const PILL_DROP_TARGET_CLASSES = 'border-dashed! border-accent/60! bg-accent-soft/15!'
const JUMP_TO_END_ICON = 'M8 3.5v9M4 8.5L8 12.5 12 8.5'
const JUMP_TO_END_BUTTON_CLASSES = `absolute bottom-4 right-5 z-20 inline-flex size-9 cursor-pointer items-center justify-center rounded-full border border-line bg-surface text-ink shadow-paper transition-colors hover:border-graphite hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const BOTTOM_THRESHOLD_PX = 48

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const ephemeral = useEphemeral()
const decisions = useDecisions()
const executionModeStore = useExecutionMode()
const shellLayout = useShellLayout()
const projectPages = useProjectPages()
const prototypeEditor = usePrototypeEditor()
const { overPrototype } = useBarPlacement()
const flow = useFlow()
const hasSubActions = computed(
  () => !flow.active && (prototypeEditor.active || (shellLayout.pagesPlacement === 'subbar' && projectPages.available)),
)

const roomRef = computed(() => props.room)
const headerRef = ref<InstanceType<typeof EphemeralComposerHeader>>()
const emptyComposerRef = ref<InstanceType<typeof EphemeralComposer>>()
const activeComposerRef = ref<InstanceType<typeof EphemeralComposer>>()
const emptyDraftInput = computed(() => emptyComposerRef.value?.inputEl)
const activeDraftInput = computed(() => activeComposerRef.value?.inputEl ?? null)
const emptyMirror = computed(() => emptyComposerRef.value?.mirrorEl)
const activeMirror = computed(() => activeComposerRef.value?.mirrorEl)
const scrollContainer = ref<HTMLElement>()
const followingEnd = ref(true)
const searchOpen = ref(false)
const searchQuery = ref('')
const stopping = ref(false)
const sendingQueuedId = ref<number | null>(null)
const graphMsg = ref<EphemeralMessage | null>(null)
const ttlMenuOpen = ref(false)
const promptModalOpen = ref(false)
const selectedRef = computed<SelectedGitRef | null>({
  get: () => ephemeral.gitRefOf(props.room.id),
  set: (value) => {
    ephemeral.setGitRef(props.room.id, value)
  },
})

const executionTarget = computed(() => roomExecutionTarget(props.room.id, props.room.projectId))
const executionMode = computed(() => executionModeStore.modeForTarget(executionTarget.value))

const messages = computed(() => ephemeral.displayMessagesOf(props.room.id))
const hasMessages = computed(() => messages.value.length > 0)
const pendingTurn = computed(() => ephemeral.pendingOf(props.room.id))
const interruptedTurn = computed(() => ephemeral.interruptedOf(props.room.id))
const queuedMessages = computed(() => ephemeral.queuedOf(props.room.id))
const turnError = computed(() => ephemeral.errorOf(props.room.id))

const currentProjectName = computed(() => {
  if (props.room.projectId === null) return null
  return projects.projects.find((p) => p.id === props.room.projectId)?.name ?? null
})
const providerLabel = computed(() => roomProviderLabel(props.room.providerId))
const activeTtlShort = computed(() => {
  if (!props.room.isTemporary) return ''
  const hours = props.room.autoCleanupHours ?? DEFAULT_CLEANUP_HOURS
  return CLEANUP_OPTIONS.find((o) => o.hours === hours)?.short || `${hours}h`
})

function scrollToBottom(behavior: ScrollBehavior = 'smooth', force = false): void {
  if (!force && !followingEnd.value) return
  void nextTick(() => {
    const el = scrollContainer.value
    if (!el) return
    el.scrollTo({ top: el.scrollHeight, behavior })
    followingEnd.value = true
  })
}

function onScroll(): void {
  const el = scrollContainer.value
  if (!el) return
  const distanceFromEnd = el.scrollHeight - el.scrollTop - el.clientHeight
  followingEnd.value = distanceFromEnd <= BOTTOM_THRESHOLD_PX
}

const composer = useEphemeralComposer({
  room: roomRef,
  hasMessages,
  selectedRef,
  executionMode,
  emptyInput: emptyDraftInput,
  activeInput: activeDraftInput,
  emptyMirror,
  activeMirror,
  onAfterSend: () => scrollToBottom('smooth', true),
})
const { draft, attachments, inline, highlight, drop } = composer

const placeholder = computed(() => t('workHub.composerPlaceholder'))
const expanded = computed(() => wantsExpandedComposer(draft.value))
const hasChips = computed(() => highlight.value.some((segment) => segment.kind !== 'text'))
const canSend = computed(
  () => (draft.value.trim() !== '' || attachments.attachments.value.length > 0) && !attachments.saving.value,
)
const pillClasses = computed(() => [
  drop.isDragOver.value
    ? PILL_DRAG_OVER_CLASSES
    : drop.showDropTarget.value
      ? PILL_DROP_TARGET_CLASSES
      : '',
])

watch(
  () => props.room.id,
  (id) => {
    ttlMenuOpen.value = false
    followingEnd.value = true
    void ephemeral.loadMessages(id).then(() => scrollToBottom('auto', true))
  },
  { immediate: true },
)

watch(
  [
    () => messages.value.length,
    () => pendingTurn.value?.phase,
    () => pendingTurn.value?.activity?.tools.length,
    () => queuedMessages.value.length,
    () => decisions.cards.filter((card) => card.roomId === props.room.id).length,
    () => turnError.value,
  ],
  () => scrollToBottom('smooth'),
)

function onGlobalKeydown(event: KeyboardEvent): void {
  if (event.altKey || event.shiftKey || !(event.ctrlKey || event.metaKey)) return
  if (event.key.toLowerCase() !== 'f' || !hasMessages.value) return
  event.preventDefault()
  headerRef.value?.focusSearch()
}

onMounted(() => window.addEventListener('keydown', onGlobalKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onGlobalKeydown))

function closePromptModal(): void {
  promptModalOpen.value = false
  void composer.placeCaret(draft.value.length)
}

function submitFromModal(): void {
  promptModalOpen.value = false
  void composer.send()
}

async function stopActiveTurn(): Promise<void> {
  if (stopping.value) return
  stopping.value = true
  try {
    await ephemeral.stopTurn(props.room.id)
  } finally {
    stopping.value = false
  }
}

async function sendQueuedNow(id: number): Promise<void> {
  if (sendingQueuedId.value !== null) return
  sendingQueuedId.value = id
  try {
    await ephemeral.sendQueuedNow(props.room.id, id)
  } finally {
    sendingQueuedId.value = null
  }
}

function quoteMessage(msg: EphemeralMessage): void {
  const author = msg.fromAgent === 'user' ? t('workHub.you') : (roster.nameOf(msg.fromAgent) || msg.fromAgent)
  composer.pendingQuote.value = { author, text: withoutVoiceCall(msg.text) }
  void composer.placeCaret(draft.value.length)
}

async function onTargetSelect(selection: ThreadModelSelection): Promise<void> {
  const nextKind = selection.kind === 'team' ? 'channel' : 'chat'
  try {
    await ephemeral.setTarget(
      props.room.id,
      nextKind,
      selection.members,
      selection.providerId,
      selection.model,
      selection.effort,
    )
    ephemeral.setError(props.room.id, null)
  } catch (e) {
    ephemeral.setError(props.room.id, String(e))
  }
}

async function selectCleanup(hours: number | null): Promise<void> {
  ttlMenuOpen.value = false
  await ephemeral.setTemporary(props.room.id, hours !== null, hours)
}

function applySuggestion(prompt: string): void {
  draft.value = prompt
  void composer.placeCaret(prompt.length)
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col overflow-hidden bg-paper" @click="ttlMenuOpen = false">
    <EphemeralComposerHeader
      v-if="hasMessages"
      ref="headerRef"
      :room="room"
      v-model:search-open="searchOpen"
      v-model:search-query="searchQuery"
      @rename="void ephemeral.rename(room.id, $event)"
      @clear="void ephemeral.clearRoom(room.id)"
    />

    <div class="relative flex min-h-0 flex-1 flex-col">
      <div
        ref="scrollContainer"
        class="flex min-h-0 min-w-0 flex-1 flex-col overflow-x-hidden overflow-y-auto px-3 py-4 sm:px-4"
        @scroll="onScroll"
      >
        <div
          v-if="!hasMessages"
          class="m-auto flex w-full max-w-[76ch] flex-col items-center gap-6"
        >
          <div class="flex flex-col items-center gap-1.5 text-center">
            <h1 class="text-title font-semibold tracking-tight text-ink">
              {{
                currentProjectName
                  ? t('workHub.headingProject', { project: currentProjectName })
                  : t('workHub.headingGlobal')
              }}
            </h1>
            <p class="text-caption text-muted">
              {{ currentProjectName ? t('workHub.subtitleProject') : t('workHub.subtitleGlobal') }}
            </p>
          </div>

          <div class="flex w-full flex-col gap-5">
            <div class="flex flex-col items-center">
              <EmptyFeedGuide intercept-apply @pick="applySuggestion" />
            </div>
            <EphemeralErrorBanner
              v-if="turnError"
              :message="turnError"
              @dismiss="ephemeral.setError(room.id, null)"
            />
            <EphemeralComposer
              ref="emptyComposerRef"
              :room="room"
              :composer="composer"
              :execution-target="executionTarget"
              v-model:selected-ref="selectedRef"
              v-model:ttl-menu-open="ttlMenuOpen"
              :expanded="expanded"
              :has-chips="hasChips"
              :can-send="canSend"
              :placeholder="placeholder"
              :active-ttl-short="activeTtlShort"
              :pill-classes="pillClasses"
              @expand="promptModalOpen = true"
              @target-select="onTargetSelect"
              @project-change="void ephemeral.setProject(room.id, $event)"
              @select-cleanup="selectCleanup"
            />
          </div>
        </div>

        <EphemeralMessageList
          v-else
          :room-id="room.id"
          :messages="messages"
          :pending-turn="pendingTurn"
          :interrupted-turn="interruptedTurn"
          :queued-messages="queuedMessages"
          :provider-id="room.providerId"
          :provider-label="providerLabel"
          :model="room.model"
          :project-id="room.projectId"
          :turn-error="turnError"
          :stopping="stopping"
          :sending-queued-id="sendingQueuedId"
          :search-query="searchQuery"
          @quote="quoteMessage"
          @graph="graphMsg = $event"
          @stop="void stopActiveTurn()"
          @resume-interrupted="void ephemeral.resumeInterrupted(room.id)"
          @discard-interrupted="void ephemeral.discardInterrupted(room.id)"
          @remove-queued="ephemeral.removeQueuedMessage(room.id, $event)"
          @send-queued-now="void sendQueuedNow($event)"
          @dismiss-error="ephemeral.setError(room.id, null)"
        />
        <BarNoticesSpacer v-if="hasMessages" @resize="scrollToBottom('auto')" />
      </div>

      <button
        v-if="!followingEnd && hasMessages"
        type="button"
        :class="JUMP_TO_END_BUTTON_CLASSES"
        :aria-label="t('team.jumpToLatest')"
        :title="t('team.jumpToLatest')"
        data-testid="ephemeral-jump-to-latest"
        @click="scrollToBottom('smooth', true)"
      >
        <UiIcon :path="JUMP_TO_END_ICON" :size="16" />
      </button>
    </div>

    <div
      v-if="!hasMessages && shellLayout.showActionBar && !overPrototype"
      :class="[
        'flex shrink-0 flex-col items-center bg-paper px-4 pt-1.5 transition-[padding-bottom] duration-220 ease-out motion-reduce:transition-none',
        hasSubActions ? 'pb-3' : 'pb-16 [@media(max-height:720px)]:pb-12',
      ]"
    >
      <ActionBar docked :room-id="room.id" :room-cwd="selectedRef?.path ?? null" />
    </div>

    <footer v-if="hasMessages" class="flex shrink-0 flex-col items-center gap-1.5 bg-paper px-4 pb-3 pt-1.5">
      <div class="flex w-full flex-col items-center gap-1.5">
        <ActionBar v-if="shellLayout.showActionBar && !overPrototype" docked :room-id="room.id" :room-cwd="selectedRef?.path ?? null" />
        <EphemeralComposer
          ref="activeComposerRef"
          :room="room"
          :composer="composer"
          :execution-target="executionTarget"
          v-model:selected-ref="selectedRef"
          v-model:ttl-menu-open="ttlMenuOpen"
          :expanded="expanded"
          :has-chips="hasChips"
          :can-send="canSend"
          :placeholder="placeholder"
          :active-ttl-short="activeTtlShort"
          :pill-classes="pillClasses"
          compact
          @expand="promptModalOpen = true"
          @target-select="onTargetSelect"
          @project-change="void ephemeral.setProject(room.id, $event)"
          @select-cleanup="selectCleanup"
        />
      </div>
    </footer>

    <PromptEditorModal
      v-model:draft="draft"
      :open="promptModalOpen"
      @close="closePromptModal"
      @submit="submitFromModal"
    />

    <UiImageViewer
      :src="inline.expanded.value ? (inline.previews.value[inline.expanded.value.path] ?? null) : null"
      :alt="inline.expanded.value?.name ?? ''"
      @close="inline.expanded.value = null"
    />

    <ContextGraphModal
      v-if="graphMsg && room.projectId !== null"
      open
      :project-id="room.projectId"
      :title="t('team.message.graphTitle')"
      :query="graphMsg.text.slice(0, 160)"
      :context-text="graphMsg.text"
      :agent="graphMsg.fromAgent !== 'user' ? graphMsg.fromAgent : undefined"
      :meta-summary="`${roster.nameOf(graphMsg.fromAgent) || graphMsg.fromAgent} · ${room.title}`"
      @close="graphMsg = null"
    />
  </section>
</template>
