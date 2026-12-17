<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { AlertTriangle, CheckCheck, CheckCircle2, Inbox as InboxIcon, ShieldAlert } from 'lucide-vue-next'
import { useDecisions, type PanelCard } from '../decisions/useDecisions'
import { useProjects } from '../projects/useProjects'
import { fetchBacklog } from '../backlog/backlogApi'
import type { BacklogItem } from '../backlog/backlogTypes'
import { useFeed } from '../team/useFeed'
import { agentName } from '../team/agents'
import LogsChannelPanel, { type LogFilter } from '../team/LogsChannelPanel.vue'
import { useLogs } from '../team/useLogs'
import { useThreads } from '../team/useThreads'
import { useNavigation } from '../../shell/useNavigation'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

type InboxTab = 'all' | 'pending' | 'logs'

const { t } = useI18n()
const decisions = useDecisions()
const projects = useProjects()
const feed = useFeed()
const logs = useLogs()
const threads = useThreads()
const navigation = useNavigation()

const activeTab = ref<InboxTab>('all')
const logFilter = ref<LogFilter>('all')
const customAnswers = ref<Record<string, string>>({})
const allProjects = ref(true)
const reviewCards = ref<Array<{ projectId: number; projectName: string; item: BacklogItem }>>([])

function projectNameOf(projectId: number | null | undefined): string {
  if (projectId == null) return ''
  return projects.projects.find((p) => p.id === projectId)?.name ?? `#${projectId}`
}

const otherProjectDecisions = computed(() => {
  if (!allProjects.value) return []
  const currentId = projects.selected?.id ?? null
  return decisions.pending
    .filter((d) => d.projectId !== null && d.projectId !== currentId)
    .sort((a, b) => a.id - b.id)
})

const blockingErrors = computed(() => {
  const currentId = projects.selected?.id ?? null
  return feed.feed
    .filter(
      (entry): entry is Extract<typeof entry, { type: 'message' }> =>
        entry.type === 'message' &&
        entry.isError === true &&
        (allProjects.value || entry.projectId === currentId || entry.projectId === null),
    )
    .slice(-10)
    .reverse()
})

function isTopLevelReviewItem(item: BacklogItem): boolean {
  return item.column === 'In review' && !item.parent
}

async function loadCrossProjectReviews(): Promise<void> {
  if (!allProjects.value) {
    const active = projects.selected
    if (!active) {
      reviewCards.value = []
      return
    }
    try {
      const snap = await fetchBacklog(active.id)
      reviewCards.value = snap.items
        .filter(isTopLevelReviewItem)
        .map((item) => ({ projectId: active.id, projectName: active.name, item }))
    } catch {
      reviewCards.value = []
    }
    return
  }
  const results = await Promise.all(
    projects.projects.map(async (proj) => {
      try {
        const snap = await fetchBacklog(proj.id)
        return snap.items
          .filter(isTopLevelReviewItem)
          .map((item) => ({ projectId: proj.id, projectName: proj.name, item }))
      } catch {
        return []
      }
    }),
  )
  reviewCards.value = results.flat()
}

async function jumpToCard(projectId: number, itemId: string): Promise<void> {
  if (projects.selected?.id !== projectId) {
    await projects.select(projectId)
  }
  navigation.openCard(itemId)
}

async function jumpToDecisionProject(projectId: number | null, itemId?: string): Promise<void> {
  if (projectId !== null && projects.selected?.id !== projectId) {
    await projects.select(projectId)
  }
  if (itemId) {
    feed.showScreen({ kind: 'thread', itemId })
    navigation.goTo('conversas')
  }
}

onMounted(() => {
  void loadCrossProjectReviews()
})

watch([allProjects, () => projects.projects.length, () => projects.selected?.id], () => {
  void loadCrossProjectReviews()
})

const needsAttentionThreads = computed(() =>
  threads.threads.filter((thread) => thread.status === 'needs-you'),
)

const totalPendingCount = computed(() => decisions.cards.length + logs.unreadCount)

// Ao abrir a aba Logs ou visualizar tudo sem pendências, marca itens não-erro informativos como lidos automaticamente.
watch(
  activeTab,
  (tab) => {
    if (tab === 'logs') {
      for (const item of logs.items) {
        if (item.kind !== 'error' && !logs.isRead(item.id)) {
          logs.markRead(item.id)
        }
      }
    }
  },
  { immediate: true },
)

function approvePermission(card: PanelCard, always = false): void {
  if (!card.permissionId) return
  decisions.answerPermission(card.permissionId, true, card.title, always)
}

function denyPermission(card: PanelCard): void {
  if (!card.permissionId) return
  decisions.answerPermission(card.permissionId, false, card.title, false)
}

function answerOption(card: PanelCard, option: string): void {
  if (card.decisionId === null) return
  decisions.answer(card.decisionId, option, option)
}

function submitCustomAnswer(card: PanelCard): void {
  if (card.decisionId === null) return
  const text = (customAnswers.value[card.key] ?? '').trim()
  if (!text) return
  decisions.answer(card.decisionId, text, text)
  customAnswers.value[card.key] = ''
}

function dismissCard(card: PanelCard): void {
  if (card.decisionId === null) return
  decisions.dismiss(card.decisionId)
}

const tabListRef = ref<HTMLElement>()

function onTabKeydown(event: KeyboardEvent): void {
  if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight' && event.key !== 'Home' && event.key !== 'End') return
  if (
    moveFocusInContainer(
      tabListRef.value,
      'button[role="tab"]',
      event.key,
      event.currentTarget as HTMLElement,
      { horizontal: true, vertical: false },
    )
  ) {
    event.preventDefault()
    const focused = document.activeElement as HTMLElement | null
    const val = focused?.dataset.inboxTab as InboxTab | undefined
    if (val) activeTab.value = val
  }
}

function openThread(itemId: string): void {
  feed.showScreen({ kind: 'thread', itemId })
  navigation.goTo('conversas')
}
</script>

<template>
  <div :class="`flex min-w-0 flex-1 flex-col overflow-hidden ${PAGE_INSET_CLASSES}`">
    <div class="min-h-0 flex-1 overflow-y-auto pr-1">
      <div class="mx-auto flex w-full max-w-4xl flex-col gap-5 pb-12 pt-1">
        <div class="flex flex-wrap items-center justify-between gap-3 border-b border-line pb-3">
          <div ref="tabListRef" role="tablist" class="inline-flex items-center gap-0.5 rounded-md border border-line bg-surface-2 p-0.75">
            <button
              v-for="tab in (['all', 'pending', 'logs'] as const)"
              :key="tab"
              type="button"
              role="tab"
              :data-inbox-tab="tab"
              :aria-selected="activeTab === tab"
              :class="[
                'inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-3 py-1 text-caption font-medium transition-colors',
                INK_FOCUS_CLASSES,
                activeTab === tab ? 'bg-ink text-bg shadow-seg' : 'text-muted hover:text-ink',
              ]"
              @click="activeTab = tab"
              @keydown="onTabKeydown"
            >
              <span>{{ t(`inboxPage.tabs.${tab}`) }}</span>
              <span
                v-if="tab === 'pending' && decisions.cards.length + needsAttentionThreads.length > 0"
                class="rounded-full px-1.5 py-0.25 text-tiny tabular-nums"
                :class="activeTab === tab ? 'bg-bg/20 text-bg' : 'bg-surface-2 text-muted'"
              >
                {{ decisions.cards.length + needsAttentionThreads.length }}
              </span>
            </button>
          </div>

          <div class="flex items-center gap-2">
            <label class="flex h-7 cursor-pointer select-none items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 text-small text-ink">
              <input v-model="allProjects" type="checkbox" class="accent-accent" data-testid="inbox-all-projects" />
              <span>{{ t('inboxPage.allProjectsToggle') }}</span>
            </label>
            <UiButton
              v-if="logs.unreadCount > 0"
              variant="quiet"
              size="sm"
              @press="logs.markAllRead()"
            >
              <UiIcon :icon="CheckCheck" :size="14" />
              {{ t('inboxPage.markAllRead') }}
            </UiButton>
          </div>
        </div>

        <div
          v-if="
            totalPendingCount === 0 &&
            otherProjectDecisions.length === 0 &&
            reviewCards.length === 0 &&
            blockingErrors.length === 0 &&
            logs.items.length === 0 &&
            needsAttentionThreads.length === 0
          "
          class="flex py-16 items-center justify-center"
        >
          <UiEmpty :title="t('inboxPage.empty')" />
        </div>

        <template v-else>
        <section
          v-if="activeTab !== 'logs' && otherProjectDecisions.length > 0"
          class="flex flex-col gap-3"
          data-testid="inbox-other-project-decisions"
        >
          <div class="flex items-center gap-2 text-caption font-semibold text-ink">
            <UiIcon :icon="ShieldAlert" :size="15" class="text-warn" />
            <span>{{ t('inboxPage.otherProjectDecisions', { count: otherProjectDecisions.length }) }}</span>
          </div>
          <div
            v-for="decision in otherProjectDecisions"
            :key="decision.id"
            class="flex flex-col gap-2 rounded-md border border-line bg-surface p-3.5"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-semibold text-accent">
                    {{ projectNameOf(decision.projectId) }}
                  </span>
                  <span class="text-tiny font-medium text-faint">{{ agentName(decision.agent) }}</span>
                </div>
                <p class="mt-1 text-body font-medium text-ink">{{ decision.title }}</p>
                <p v-if="decision.detail" class="mt-0.5 text-small text-muted">{{ decision.detail }}</p>
              </div>
              <UiButton
                variant="quiet"
                size="sm"
                @press="jumpToDecisionProject(decision.projectId, decision.itemId ?? undefined)"
              >
                {{ t('inboxPage.openProject') }}
              </UiButton>
            </div>
            <div v-if="decision.options.length > 0" class="flex flex-wrap gap-1.5">
              <UiButton
                v-for="option in decision.options"
                :key="option"
                variant="quiet"
                size="sm"
                @press="decisions.answer(decision.id, option, option)"
              >
                {{ option }}
              </UiButton>
            </div>
          </div>
        </section>

        <section
          v-if="activeTab !== 'logs' && reviewCards.length > 0"
          class="flex flex-col gap-2"
          data-testid="inbox-review-cards"
        >
          <div class="flex items-center gap-2 text-caption font-semibold text-ink">
            <UiIcon :icon="CheckCircle2" :size="15" class="text-ok" />
            <span>{{ t('inboxPage.readyForReview', { count: reviewCards.length }) }}</span>
          </div>
          <div class="flex flex-col gap-2">
            <button
              v-for="entry in reviewCards"
              :key="`${entry.projectId}:${entry.item.id}`"
              type="button"
              :class="`flex cursor-pointer items-center justify-between gap-3 rounded-md border border-line bg-surface px-3.5 py-2.5 text-left transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`"
              @click="jumpToCard(entry.projectId, entry.item.id)"
            >
              <div class="flex min-w-0 items-center gap-2">
                <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny font-semibold text-muted">
                  {{ entry.projectName }}
                </span>
                <span class="truncate text-body font-medium text-ink">{{ entry.item.title }}</span>
              </div>
              <span class="shrink-0 text-small font-medium text-accent">{{ t('inboxPage.openCard') }}</span>
            </button>
          </div>
        </section>

        <section
          v-if="activeTab !== 'logs' && blockingErrors.length > 0"
          class="flex flex-col gap-2"
          data-testid="inbox-blocking-errors"
        >
          <div class="flex items-center gap-2 text-caption font-semibold text-danger">
            <UiIcon :icon="AlertTriangle" :size="15" />
            <span>{{ t('inboxPage.blockingFailures', { count: blockingErrors.length }) }}</span>
          </div>
          <div
            v-for="err in blockingErrors"
            :key="err.id"
            class="flex items-center justify-between gap-3 rounded-md border border-danger/30 bg-danger/5 px-3.5 py-2 text-small"
          >
            <div class="flex min-w-0 items-center gap-2">
              <span v-if="err.projectId" class="shrink-0 rounded-sm bg-surface px-1.5 py-0.5 text-tiny font-semibold text-muted">
                {{ projectNameOf(err.projectId) }}
              </span>
              <span class="truncate text-ink">{{ err.text }}</span>
            </div>
            <UiButton
              v-if="err.projectId"
              variant="quiet"
              size="sm"
              @press="jumpToDecisionProject(err.projectId, err.itemId ?? undefined)"
            >
              {{ t('inboxPage.openProject') }}
            </UiButton>
          </div>
        </section>
        <section v-if="activeTab !== 'logs' && decisions.cards.length > 0" class="flex flex-col gap-2.5">
          <div class="flex items-center gap-2">
            <UiIcon :icon="ShieldAlert" :size="15" class="text-warn" />
            <h2 class="text-label font-semibold text-ink">
              {{ t('inboxPage.pendingDecisions', { count: decisions.cards.length }) }}
            </h2>
          </div>

          <div
            v-for="card in decisions.cards"
            :key="card.key"
            class="flex flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <span class="rounded-sm bg-warn-soft px-1.5 py-0.5 text-tiny font-semibold text-warn-text">
                    {{ agentName(card.agent) }}
                  </span>
                  <span class="truncate text-caption font-semibold text-ink">{{ card.title }}</span>
                </div>
                <p v-if="card.detail" class="mt-1 whitespace-pre-wrap font-mono text-small text-muted">
                  {{ card.detail }}
                </p>
              </div>
              <button
                v-if="card.decisionId !== null"
                type="button"
                class="cursor-pointer text-tiny text-faint hover:text-ink"
                @click="dismissCard(card)"
              >
                {{ t('inboxPage.dismiss') }}
              </button>
            </div>

            <div v-if="card.permissionId" class="flex flex-wrap items-center gap-2">
              <UiButton variant="primary" size="sm" @press="approvePermission(card, false)">
                {{ t('inboxPage.allowOnce') }}
              </UiButton>
              <UiButton variant="quiet" size="sm" @press="approvePermission(card, true)">
                {{ t('inboxPage.allowAlways') }}
              </UiButton>
              <UiButton variant="quiet" size="sm" @press="denyPermission(card)">
                {{ t('inboxPage.deny') }}
              </UiButton>
            </div>

            <div v-else class="flex flex-col gap-2">
              <div v-if="card.options.length > 0" class="flex flex-wrap gap-1.5">
                <UiButton
                  v-for="option in card.options"
                  :key="option"
                  variant="quiet"
                  size="sm"
                  @press="answerOption(card, option)"
                >
                  {{ option }}
                </UiButton>
              </div>
              <div class="flex gap-2">
                <input
                  v-model="customAnswers[card.key]"
                  type="text"
                  class="min-w-0 flex-1 rounded-sm border border-line bg-surface-2 px-2.5 py-1.5 text-small text-ink outline-none focus:border-accent"
                  :placeholder="t('inboxPage.answerPlaceholder')"
                  @keydown.enter="submitCustomAnswer(card)"
                />
                <UiButton
                  variant="primary"
                  size="sm"
                  :disabled="!(customAnswers[card.key] ?? '').trim()"
                  @press="submitCustomAnswer(card)"
                >
                  {{ t('inboxPage.sendAnswer') }}
                </UiButton>
              </div>
            </div>
          </div>
        </section>

        <section v-if="activeTab !== 'logs' && needsAttentionThreads.length > 0" class="flex flex-col gap-2">
          <div class="flex items-center gap-2">
            <UiIcon :icon="InboxIcon" :size="15" class="text-accent" />
            <h2 class="text-label font-semibold text-ink">
              {{ t('inboxPage.threadsNeedingYou', { count: needsAttentionThreads.length }) }}
            </h2>
          </div>
          <div class="flex flex-col gap-1.5">
            <button
              v-for="thread in needsAttentionThreads"
              :key="thread.itemId"
              type="button"
              class="flex cursor-pointer items-center justify-between gap-3 rounded-md border border-line bg-surface px-3.5 py-2.5 text-left transition-colors hover:bg-hover"
              @click="openThread(thread.itemId)"
            >
              <div class="min-w-0">
                <span class="block truncate text-caption font-semibold text-ink">{{ thread.title }}</span>
                <span class="block truncate text-tiny text-muted">{{ thread.publicId ?? thread.itemId }}</span>
              </div>
              <span class="shrink-0 rounded-sm bg-accent-soft px-2 py-0.5 text-tiny font-medium text-accent">
                {{ t('inboxPage.openThread') }}
              </span>
            </button>
          </div>
        </section>

        <section v-if="activeTab !== 'pending'" class="flex flex-col gap-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h2 class="text-label font-semibold text-ink">{{ t('inboxPage.logsHeading') }}</h2>
            <div class="inline-flex flex-wrap items-center gap-1">
              <button
                v-for="f in (['all', 'unread', 'error', 'decision'] as const)"
                :key="f"
                type="button"
                :class="[
                  'cursor-pointer rounded-full border px-2.5 py-0.5 text-tiny font-medium transition-colors',
                  logFilter === f
                    ? 'border-accent bg-accent-soft text-ink'
                    : 'border-line bg-surface text-muted hover:bg-hover hover:text-ink',
                ]"
                @click="logFilter = f"
              >
                {{ t(`inboxPage.logFilters.${f}`) }}
              </button>
            </div>
          </div>
          <LogsChannelPanel v-if="logs.items.length > 0" :filter="logFilter" />
          <p v-else class="rounded-md border border-line bg-surface px-4 py-6 text-center text-small text-muted">
            {{ t('inboxPage.noLogs') }}
          </p>
        </section>
        </template>
      </div>
    </div>
  </div>
</template>
