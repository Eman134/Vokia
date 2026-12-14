<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { CheckCheck, Inbox as InboxIcon, ShieldAlert } from 'lucide-vue-next'
import { useDecisions, type PanelCard } from '../decisions/useDecisions'
import { useFeed } from '../team/useFeed'
import { agentName } from '../team/agents'
import LogsChannelPanel, { type LogFilter } from '../team/LogsChannelPanel.vue'
import { useLogs } from '../team/useLogs'
import { useThreads } from '../team/useThreads'
import { useNavigation } from '../../shell/useNavigation'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

type InboxTab = 'all' | 'pending' | 'logs'

const { t } = useI18n()
const decisions = useDecisions()
const feed = useFeed()
const logs = useLogs()
const threads = useThreads()
const navigation = useNavigation()

const activeTab = ref<InboxTab>('all')
const logFilter = ref<LogFilter>('all')
const customAnswers = ref<Record<string, string>>({})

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
          <div role="tablist" class="inline-flex items-center rounded-lg border border-line bg-surface p-0.5">
            <button
              v-for="tab in (['all', 'pending', 'logs'] as const)"
              :key="tab"
              type="button"
              role="tab"
              :aria-selected="activeTab === tab"
              :class="[
                'inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1 text-caption font-medium transition-colors',
                INK_FOCUS_CLASSES,
                activeTab === tab ? 'bg-ink text-bg' : 'text-muted hover:text-ink',
              ]"
              @click="activeTab = tab"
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

          <UiButton
            v-if="logs.unreadCount > 0"
            variant="quiet"
            size="sm"
            @click="logs.markAllRead()"
          >
            <UiIcon :icon="CheckCheck" :size="14" />
            {{ t('inboxPage.markAllRead') }}
          </UiButton>
        </div>

        <div
          v-if="totalPendingCount === 0 && logs.items.length === 0 && needsAttentionThreads.length === 0"
          class="flex py-16 items-center justify-center"
        >
          <UiEmpty :title="t('inboxPage.empty')" />
        </div>

        <template v-else>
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
              <UiButton variant="primary" size="sm" @click="approvePermission(card, false)">
                {{ t('inboxPage.allowOnce') }}
              </UiButton>
              <UiButton variant="quiet" size="sm" @click="approvePermission(card, true)">
                {{ t('inboxPage.allowAlways') }}
              </UiButton>
              <UiButton variant="quiet" size="sm" @click="denyPermission(card)">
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
                  @click="answerOption(card, option)"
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
                  @click="submitCustomAnswer(card)"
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
