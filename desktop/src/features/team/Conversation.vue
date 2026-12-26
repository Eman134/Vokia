<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import ArtifactLightbox from '../artifacts/preview/ArtifactLightbox.vue'
import { useBacklog } from '../backlog/useBacklog'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useProjects } from '../projects/useProjects'
import ConversationBanners from './conversation/ConversationBanners.vue'
import ConversationSearchBar from './conversation/ConversationSearchBar.vue'
import ConversationHeader from './conversation/ConversationHeader.vue'
import BarNoticesSpacer from './bar/BarNoticesSpacer.vue'
import ConversationTimeline from './conversation/ConversationTimeline.vue'
import EmptyFeedGuide from './conversation/EmptyFeedGuide.vue'
import PendingActivityList from './conversation/PendingActivityList.vue'
import ScreenInboxCards from './conversation/ScreenInboxCards.vue'
import ThreadInstancesBar from './conversation/ThreadInstancesBar.vue'
import { useActiveThread } from './conversation/useActiveThread'
import { useConversationScroll } from './conversation/useConversationScroll'
import { useFollowTriggers } from './conversation/useFollowTriggers'
import { useMessageFocus } from './conversation/useMessageFocus'
import { usePendingActivity } from './conversation/usePendingActivity'
import { useScreenInbox } from './conversation/useScreenInbox'
import { useScreenTitle } from './conversation/useScreenTitle'
import { useThreadSearch } from './conversation/useThreadSearch'
import { useThreadRunCards } from './conversation/useThreadRunCards'
import ConversationComposer from './ConversationComposer.vue'
import LogsChannelPanel, { type LogFilter } from './LogsChannelPanel.vue'
import LogsFilterBar from './LogsFilterBar.vue'
import QueuedEntry from './QueuedEntry.vue'
import type { LinkedArtifact } from './taskCard/taskCardApi'
import TaskRunMini from './taskCard/TaskRunMini.vue'
import { hasRunControls } from './taskCard/taskRunView'
import TriageChannelPanel from './TriageChannelPanel.vue'
import { useFeed } from './useFeed'
import { useLogs } from './useLogs'
import { useQueueItems } from './useQueueItems'

const PANEL_CLASSES = 'flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper min-h-[20rem] @2xl/page:min-h-0 @3xl/page:flex-[1_1_420px]'
// overflow-anchor desligado: useVirtualTimeline já compensa o scroll e o ancoramento do navegador duplicaria o ajuste.
const BODY_CLASSES = `[overflow-anchor:none] flex min-h-0 flex-1 flex-col overflow-y-auto px-2 py-1.5 @lg/page:px-3 @2xl/page:px-4 @2xl/page:py-2 ${HIDDEN_SCROLLBAR_CLASSES}`
const JUMP_TO_END_ICON = 'M8 3.5v9M4 8.5L8 12.5 12 8.5'
const JUMP_TO_END_BUTTON_CLASSES = `absolute bottom-4 right-5 z-20 inline-flex size-9 cursor-pointer items-center justify-center rounded-full border border-line bg-surface text-ink shadow-paper transition-colors hover:border-graphite hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const LOAD_OLDER_BUTTON_CLASSES = `cursor-pointer rounded-full border border-line bg-surface px-3 py-1 text-small font-medium text-muted transition-colors duration-150 hover:bg-surface-2 hover:text-ink disabled:cursor-not-allowed disabled:opacity-60 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const MASCOT_LOOK = 'tudo-em-dia'

const { t } = useI18n()
const feed = useFeed()
const logs = useLogs()
const backlog = useBacklog()
const projects = useProjects()
const queueItems = useQueueItems()

const active = useActiveThread()
const runCards = useThreadRunCards(active.rootId)
const title = useScreenTitle(active, runCards)
const inbox = useScreenInbox(active, runCards)
const pending = usePendingActivity(active)
const scroll = useConversationScroll()
const { scroller, followingEnd } = scroll
const { highlightedKey, scrollTo: scrollToMessage } = useMessageFocus(scroll)
const threadSearch = useThreadSearch(scroll, scrollToMessage)
const searchBar = ref<InstanceType<typeof ConversationSearchBar> | null>(null)
useFollowTriggers(scroll, inbox, pending, active)

const logsFilter = ref<LogFilter>('all')
const filtersExpanded = ref(false)
const clearFailure = ref<string | null>(null)
const lightboxArtifact = ref<LinkedArtifact | null>(null)

const hasVisibleElements = computed(
  () =>
    feed.timeline.length > 0 ||
    inbox.hasCards.value ||
    pending.liveRuns.value.length > 0 ||
    pending.quietGroups.value.length > 0 ||
    (feed.screen.kind === 'triage' && backlog.triagingIds.size > 0) ||
    (feed.screen.kind === 'logs' && logs.items.length > 0),
)
// O card atual já tem o Parar da task inteira; um segundo no bloco do agente confundiria os dois.
const stopsFromCard = computed(() => runCards.shownLive.value !== undefined && hasRunControls(runCards.shownLive.value))

// O card pode estar fora da lista virtualizada: primeiro a posição, depois o elemento já montado.
async function showCurrentRun(): Promise<void> {
  const index = feed.timeline.findIndex((item) => item.key === runCards.currentKey.value)
  if (index === -1) return
  await scroll.virtual.scrollToIndex(index, 'center')
  runCards.currentElement.value?.scrollIntoView({ block: 'center' })
}

function onSearchShortcut(event: KeyboardEvent): void {
  if (event.altKey || event.shiftKey || !(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 'f') return
  if (feed.screen.kind === 'logs' || feed.screen.kind === 'triage') return
  event.preventDefault()
  if (threadSearch.open.value) searchBar.value?.focusInput()
  else threadSearch.show()
}

onMounted(() => window.addEventListener('keydown', onSearchShortcut))
onBeforeUnmount(() => window.removeEventListener('keydown', onSearchShortcut))

const showsComposer = computed(() => projects.selected !== null && feed.screen.kind !== 'triage' && feed.screen.kind !== 'logs')
</script>

<template>
  <section :class="PANEL_CLASSES">
    <ConversationHeader
      :active="active"
      :title="title"
      :filters-expanded="filtersExpanded"
      @toggle-filters="filtersExpanded = !filtersExpanded"
      @clear-failed="clearFailure = $event"
    />
    <ConversationBanners :active="active" />
    <ThreadInstancesBar
      v-if="feed.screen.kind === 'thread' && active.hasFilters.value && filtersExpanded && active.thread.value"
      :thread="active.thread.value"
      :agent="feed.screen.agent"
      :sub-item-id="feed.screen.subItemId"
    />
    <LogsFilterBar v-if="feed.screen.kind === 'logs' && logs.items.length > 0" v-model="logsFilter" />
    <ConversationSearchBar v-if="threadSearch.open.value" ref="searchBar" :search="threadSearch" />
    <div class="relative flex min-h-0 flex-1 flex-col">
      <section ref="scroller" :class="BODY_CLASSES" @scroll="scroll.onScroll">
        <TaskRunMini v-if="runCards.shownLive.value" :card="runCards.shownLive.value" :target="runCards.currentElement.value" :root="scroller ?? null" @reveal="showCurrentRun" />
        <UiNotice v-if="clearFailure" class="mb-6" :text="clearFailure" @close="clearFailure = null" />
        <TriageChannelPanel v-if="feed.screen.kind === 'triage'" />
        <LogsChannelPanel v-else-if="feed.screen.kind === 'logs'" :filter="logsFilter" />
        <UiEmpty v-if="projects.loaded && projects.selected === null" class="m-auto" :title="t('team.noProjectTitle')" :text="t('team.noProjectText')">
          <template #mascot><VokiaMascot :look="MASCOT_LOOK" /></template>
        </UiEmpty>
        <UiEmpty v-else-if="!hasVisibleElements && feed.feed.length === 0" class="m-auto" :title="t('team.emptyFeedTitle')" :text="t('team.emptyFeedHint')">
          <template #mascot><VokiaMascot :look="MASCOT_LOOK" /></template>
          <template #action><EmptyFeedGuide /></template>
        </UiEmpty>
        <UiEmpty v-else-if="!hasVisibleElements" class="m-auto" :title="t('team.emptyScreenTitle', { label: title.label.value })">
          <template #mascot><VokiaMascot :look="MASCOT_LOOK" /></template>
          <template #action><EmptyFeedGuide /></template>
        </UiEmpty>
        <div v-if="feed.currentHistoryHasMore && feed.screen.kind !== 'logs'" class="mb-2 flex justify-center">
          <button type="button" :disabled="feed.currentHistoryLoading" :class="LOAD_OLDER_BUTTON_CLASSES" @click="scroll.loadOlder">
            {{ feed.currentHistoryLoading ? t('team.loadingOlderMessages') : t('team.loadOlderMessages') }}
          </button>
        </div>
        <ConversationTimeline
          v-if="feed.screen.kind !== 'logs'"
          :scroll="scroll"
          :run-cards="runCards"
          :highlighted-key="highlightedKey"
          :search-matches="threadSearch.matchSet.value"
          :search-current-key="threadSearch.currentKey.value"
          @open-artifact="lightboxArtifact = $event"
          @show-current-run="showCurrentRun"
        />
        <ScreenInboxCards :inbox="inbox" />
        <PendingActivityList :activity="pending" :item-id="active.itemId.value" :hide-stop="stopsFromCard" />
        <ol v-if="feed.screen.kind !== 'logs' && queueItems.length > 0" :aria-label="t('team.queue.pendingLabel')" class="mt-3 flex w-full min-w-0 flex-col gap-3">
          <li v-for="request in queueItems" :key="request.id"><QueuedEntry :request="request" /></li>
        </ol>
        <BarNoticesSpacer @resize="scroll.followEnd()" />
      </section>
      <button
        v-if="!followingEnd && hasVisibleElements"
        type="button"
        :class="JUMP_TO_END_BUTTON_CLASSES"
        :aria-label="t('team.jumpToLatest')"
        :title="t('team.jumpToLatest')"
        data-testid="jump-to-latest"
        @click="scroll.jumpToEnd()"
      >
        <UiIcon :path="JUMP_TO_END_ICON" :size="16" />
      </button>
    </div>
    <ConversationComposer v-if="showsComposer" :steps-card="runCards.latest.value" />
    <ArtifactLightbox :artifact="lightboxArtifact" @close="lightboxArtifact = null" />
  </section>
</template>
