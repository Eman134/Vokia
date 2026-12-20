<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, type ComponentPublicInstance } from 'vue'
import { useI18n } from 'vue-i18n'
import { motion } from 'motion-v'
import type { ComposeSize } from './pageActions'
import { useConnection } from './useConnection'
import { useFeed } from './useFeed'
import { useFlow } from './useFlow'
import { useTeamStatus } from './useTeamStatus'
import { useRequests } from './useRequests'
import { useDecisions } from '../decisions/useDecisions'
import { useAgentControl } from '../panel/useAgentControl'
import { useUsageLimit } from '../usage/useUsageLimit'
import { useAppPreferences } from '../settings/useAppPreferences'
import { useThreads } from './useThreads'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import PermissionInline from './PermissionInline.vue'
import PausedAgents from './PausedAgents.vue'
import UsageLimitNotice from './UsageLimitNotice.vue'
import FlowSteps from './FlowSteps.vue'
import Balloon from '../balloon/Balloon.vue'
import BtwWindow from './bar/BtwWindow.vue'
import { useErrorNotices } from '../balloon/useErrorNotices'
import PanelShell from '../panel/PanelShell.vue'
import { BAR_COLLAPSE_TOTAL_MS, BAR_FADE_CLASSES, BAR_SPRING, BAR_WRAP_CLASSES, PILL_CLASSES, PILL_ULTRA_CLASSES } from './bar/barClasses'
import ComposerField from './bar/ComposerField.vue'
import type { FieldSelection } from './bar/composerFocus'
import PromptEditorModal from './bar/PromptEditorModal.vue'
import { wantsExpandedComposer } from './bar/expandedDraft'
import { usePromptDecision } from './usePromptDecision'
import EconomyModeSelector from './bar/EconomyModeSelector.vue'
import ExecutionModeSelector from './bar/ExecutionModeSelector.vue'
import DecisionsButton from './bar/DecisionsButton.vue'
import MemorySuggestionsButton from './bar/MemorySuggestionsButton.vue'
import OfflineNotice from './bar/OfflineNotice.vue'
import QueueButton from './bar/QueueButton.vue'
import StatusRing from './bar/StatusRing.vue'
import { useLearningSuggestions } from '../memory/useLearningSuggestions'
import { useComposerSubmit } from './bar/useComposerSubmit'
import { hasComposerContent, showsInlinePermission } from './bar/inlinePermission'
import { usePageActions } from './bar/usePageActions'
import { listenFileDrops } from '../attachments/attachmentsApi'
import SubActionsBar from './bar/SubActionsBar.vue'

const COMPACT_WIDTH_CLASS = 'w-fit max-w-[min(32rem,100%)]'
const COLLAPSE_MS = BAR_COLLAPSE_TOTAL_MS
const HOVER_LINGER_MS = 1400
const EXPANDED_WIDTH_CLASS = 'w-full max-w-full'
const ULTRA_EXPANDED_WIDTH_CLASS = 'w-full max-w-3xl'
// Em janelas estreitas os controles ao redor do campo tomam a largura toda; menos espaço entre eles devolve o mínimo ao campo.
const NARROW_GAP_CLASS = 'max-sm:gap-1.5'
// Abaixo de sm a coluna do trilho deixaria a pílula estreita demais para os controles: ela passa a ocupar a janela com 16 px de margem.
const NARROW_WRAP_CLASS = 'max-sm:left-4 max-sm:right-4'
// Coluna: a SubActionsBar fica acima da pílula e conta na altura que os popups usam para se ancorar.
const STACK_CLASS = 'flex-col items-center gap-2'
const CONVERSATION_EXPANDED_WIDTH_CLASS = 'w-fit max-w-full'
const CONTENT_WIDTH_CLASS = 'w-fit max-w-full'

const emit = defineEmits<{
  compose: [size: ComposeSize]
}>()

const { t } = useI18n()
const connection = useConnection()
const feed = useFeed()
const flow = useFlow()
const pillRef = ref<ComponentPublicInstance | null>(null)
const pillElement = computed(() => pillRef.value?.$el ?? null)
const { draft, confirmed, deliveryMode, attachments, submit } = useComposerSubmit()
const { thinking: decisionThinking, result: decisionResult } = usePromptDecision(() => draft.value)
const hovered = ref(false)
const collapsing = ref(false)
let collapseTimer: ReturnType<typeof setTimeout> | undefined
let hoverLingerTimer: ReturnType<typeof setTimeout> | undefined
const focusWithin = ref(false)
const queueOpen = ref(false)
const memoryOpen = ref(false)
const menuOpen = ref(false)
const modeOpen = ref(false)
const agentPickerOpen = ref(false)
const fieldHandoff = ref<FieldSelection | null>(null)
const promptModalOpen = ref(false)
const dictating = ref(false)
const { railPage } = usePageActions((size) => emit('compose', size))

const isConversationPage = computed(() => railPage.value === 'conversas')
const hasDraft = computed(() => hasComposerContent(draft.value, attachments.attachments.value.length, confirmed.value.size))
const activeDraft = computed(() => !isConversationPage.value && hasDraft.value)
const interacting = computed(
  () =>
    activeDraft.value ||
    hovered.value ||
    focusWithin.value ||
    menuOpen.value ||
    queueOpen.value ||
    modeOpen.value ||
    agentPickerOpen.value ||
    promptModalOpen.value ||
    dictating.value,
)
const inlinePermission = computed(() =>
  showsInlinePermission({
    flowActive: flow.active,
    pendingCount: feed.projectPermissions.length,
    hasContent: activeDraft.value,
  }),
)
const prefs = useAppPreferences()
// Sempre aberta vale para a pílula inteira: largura, campo de texto e controles, sem passar pelo modo compacto.
const composerOpen = computed(() => prefs.actionBarMode === 'always-open' || interacting.value)
const pillExpanded = computed(() => composerOpen.value || inlinePermission.value)
const threadsStore = useThreads()
const quickThreads = computed(() => {
  const priority = (status: string) => (status === 'needs-you' ? 0 : status === 'working' ? 1 : 2)
  return [...threadsStore.threads]
    .sort((a, b) => priority(a.status) - priority(b.status) || b.lastActivity - a.lastActivity)
    .slice(0, 3)
})
const expanded = computed(() => flow.active || pillExpanded.value)
// O botão de decisões só existe fora do fluxo; sem ele, ou na barra compacta, o painel centraliza.
const panelAnchoredToIcon = computed(() => expanded.value && !flow.active)
const canAsk = computed(() => flow.flow !== 'onboarding')
const ultraExpanded = computed(
  () =>
    !isConversationPage.value &&
    !promptModalOpen.value &&
    canAsk.value &&
    expanded.value &&
    !inlinePermission.value &&
    !flow.active &&
    wantsExpandedComposer(draft.value),
)
const statusStore = useTeamStatus()
const requests = useRequests()
const decisions = useDecisions()
const control = useAgentControl()
const usageLimit = useUsageLimit()
const learningSuggestions = useLearningSuggestions()
useErrorNotices()
// Com layoutDependency o Motion só remede quando esta chave muda: hover, fluxo e conteúdo dos filhos entram aqui.
const layoutKey = computed(() =>
  [
    interacting.value,
    ultraExpanded.value,
    inlinePermission.value,
    flow.active,
    flow.flow,
    flow.step,
    statusStore.statusText,
    decisions.pendingCount,
    learningSuggestions.pendingCount,
    requests.projectQueue.length,
    control.pausedList.length,
    usageLimit.visible,
    feed.projectPermissions.length,
    feed.activeAgents.length,
    attachments.attachments.value.length,
    attachments.saving.value,
  ].join('|'),
)
const pillWidthClass = computed(() => {
  if (ultraExpanded.value) {
    return ULTRA_EXPANDED_WIDTH_CLASS
  }
  if (isConversationPage.value && expanded.value && !flow.active) {
    return CONVERSATION_EXPANDED_WIDTH_CLASS
  }
  if (canAsk.value && !isConversationPage.value && pillExpanded.value) {
    return EXPANDED_WIDTH_CLASS
  }
  return flow.active ? CONTENT_WIDTH_CLASS : COMPACT_WIDTH_CLASS
})

// Sem isto o rótulo é cortado com "…" nos quadros em que a pílula já está mais estreita que o texto.
watch(pillExpanded, (active) => {
  clearTimeout(collapseTimer)
  collapsing.value = !active
  if (!active) {
    collapseTimer = setTimeout(() => (collapsing.value = false), COLLAPSE_MS)
  }
})

watch([expanded, memoryOpen], ([isExpanded, isOpen]) => {
  if (!isExpanded && isOpen) memoryOpen.value = false
})

watch(
  () => decisions.open,
  (open) => {
    if (open) queueOpen.value = false
  },
)

watch(menuOpen, (open) => {
  if (open) {
    queueOpen.value = false
    memoryOpen.value = false
    modeOpen.value = false
    agentPickerOpen.value = false
  }
})

watch(queueOpen, (open) => {
  if (open) {
    decisions.setOpen(false)
    memoryOpen.value = false
    modeOpen.value = false
    agentPickerOpen.value = false
  }
})

watch(memoryOpen, (open) => {
  if (open) {
    queueOpen.value = false
    modeOpen.value = false
    agentPickerOpen.value = false
  }
})

watch(modeOpen, (open) => {
  if (open) {
    queueOpen.value = false
    memoryOpen.value = false
    agentPickerOpen.value = false
  }
})

watch(agentPickerOpen, (open) => {
  if (open) {
    queueOpen.value = false
    memoryOpen.value = false
    modeOpen.value = false
  }
})

// O pointerleave se perde quando a pílula muda sob o cursor parado; sem reconciliar, hovered fica true e a barra não recolhe.
watch(hovered, (isHovered, _previous, onCleanup) => {
  if (!isHovered) {
    return
  }
  document.addEventListener('pointermove', reconcileHover)
  onCleanup(() => document.removeEventListener('pointermove', reconcileHover))
})

// O ouvinte vive o tempo do componente: a barra é desmontada offline e remontada, e um ouvinte esquecido duplicaria anexos.
let stopFileDrops: (() => void) | undefined
let unmounted = false

onMounted(async () => {
  const stop = await listenFileDrops((paths) => {
    if (!isConversationPage.value && canAsk.value && connection.online) {
      void attachments.addPaths(paths)
    }
  })
  if (unmounted) {
    stop()
  } else {
    stopFileDrops = stop
  }
})

onUnmounted(() => {
  unmounted = true
  stopFileDrops?.()
  clearTimeout(collapseTimer)
  clearTimeout(hoverLingerTimer)
})

function onFocusOut(event: FocusEvent): void {
  if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) {
    focusWithin.value = false
  }
}

function onPointerEnter(): void {
  clearTimeout(hoverLingerTimer)
  hovered.value = true
}

function scheduleHoverCollapse(): void {
  clearTimeout(hoverLingerTimer)
  hoverLingerTimer = setTimeout(() => {
    hovered.value = false
  }, HOVER_LINGER_MS)
}

function reconcileHover(): void {
  if (!pillElement.value?.matches(':hover')) {
    scheduleHoverCollapse()
  }
}

function onPointerLeave(): void {
  scheduleHoverCollapse()
}
</script>

<template>
  <div v-if="connection.online" :class="BAR_FADE_CLASSES" aria-hidden="true" data-testid="action-bar-fade" />
  <div v-if="connection.online" :class="[BAR_WRAP_CLASSES, NARROW_WRAP_CLASS, STACK_CLASS]">
    <BtwWindow />
    <Balloon />
    <PanelShell v-if="!panelAnchoredToIcon" />
    <SubActionsBar />
    <motion.form
      ref="pillRef"
      layout
      :layout-dependency="layoutKey"
      :transition="BAR_SPRING"
      :class="[ultraExpanded ? PILL_ULTRA_CLASSES : PILL_CLASSES, NARROW_GAP_CLASS, pillWidthClass]"
      @pointerenter="onPointerEnter"
      @pointerleave="onPointerLeave"
      @focusin="focusWithin = true"
      @focusout="onFocusOut"
      @submit.prevent="submit"
    >
      <div
        v-if="hovered"
        class="pointer-events-auto absolute -inset-x-5 -top-7 -bottom-3 -z-10 rounded-full"
        aria-hidden="true"
        data-testid="action-bar-safe-hover-zone"
      />
      <template v-if="ultraExpanded">
        <ComposerField
          v-if="!isConversationPage"
          v-model:draft="draft"
          v-model:confirmed="confirmed"
          v-model:delivery-mode="deliveryMode"
          v-model:agent-picker-open="agentPickerOpen"
          v-model:handoff="fieldHandoff"
          :can-ask="canAsk"
          :interacting="composerOpen"
          :inline-permission="inlinePermission"
          :rail-page="railPage"
          :pill="pillElement"
          :attachments="attachments"
          ultra-expanded
          @menu-open="menuOpen = $event"
          @submit="submit"
          @open-modal="promptModalOpen = true"
          @dictating="dictating = $event"
        />
        <div class="flex items-center justify-between gap-2 px-0.5">
          <div class="flex min-w-0 items-center gap-2">
            <StatusRing
              v-if="prefs.actionBarShowFlame"
              :expanded="expanded"
              :collapsing="collapsing"
              :can-ask="canAsk"
              :has-draft="hasDraft"
              :decision-score="decisionResult?.score ?? null"
              :decision-thinking="decisionThinking"
              :decision-suggestion="decisionResult?.suggestions[0] ?? null"
            />
            <ExecutionModeSelector v-model:open="modeOpen" />
            <EconomyModeSelector />
            <PausedAgents />
            <UsageLimitNotice />
            <div
              v-if="requests.pendingQuote"
              class="flex max-w-48 shrink-0 items-center gap-1 rounded-full border border-line bg-surface px-2 py-0.5 text-tiny text-ink"
              data-testid="composer-quote-chip"
            >
              <span class="truncate">{{ t('team.composer.quotingShort', { author: requests.pendingQuote.author }) }}</span>
              <button
                type="button"
                class="cursor-pointer text-muted hover:text-ink"
                :aria-label="t('team.composer.removeQuote')"
                @click="requests.clearPendingQuote()"
              >
                ×
              </button>
            </div>
          </div>
          <div class="flex shrink-0 items-center gap-1">
            <MemorySuggestionsButton v-model:open="memoryOpen" />
            <DecisionsButton :expanded="expanded" />
            <QueueButton v-model:open="queueOpen" />
            <button
              type="submit"
              class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-full bg-ink px-2.5 text-caption font-semibold text-bg transition-opacity hover:opacity-90"
              :title="t('team.composer.sendShortcutTitle')"
              data-testid="action-bar-ultra-send"
            >
              <span>{{ t('team.composer.sendLabel') }}</span>
              <span aria-hidden="true">↵</span>
            </button>
          </div>
        </div>
      </template>
      <template v-else>
        <StatusRing
          v-if="prefs.actionBarShowFlame"
          :expanded="expanded"
          :collapsing="collapsing"
          :can-ask="canAsk"
          :has-draft="hasDraft"
          :decision-score="decisionResult?.score ?? null"
          :decision-thinking="decisionThinking"
          :decision-suggestion="decisionResult?.suggestions[0] ?? null"
        />
        <PermissionInline v-if="inlinePermission" />
        <PausedAgents />
        <UsageLimitNotice />
        <FlowSteps v-if="flow.active && prefs.actionBarShowSteps" />
        <div class="flex shrink-0 items-center gap-0.5 empty:hidden">
          <ExecutionModeSelector v-if="canAsk && expanded && !flow.active && !inlinePermission" v-model:open="modeOpen" />
          <EconomyModeSelector v-if="canAsk && expanded && !flow.active && !inlinePermission" />
        </div>
        <div
          v-if="requests.pendingQuote && expanded"
          class="flex max-w-48 shrink-0 items-center gap-1 rounded-full border border-line bg-surface px-2 py-0.5 text-tiny text-ink"
          data-testid="composer-quote-chip"
        >
          <span class="truncate">{{ t('team.composer.quotingShort', { author: requests.pendingQuote.author }) }}</span>
          <button
            type="button"
            class="cursor-pointer text-muted hover:text-ink"
            :aria-label="t('team.composer.removeQuote')"
            @click="requests.clearPendingQuote()"
          >
            ×
          </button>
        </div>
        <ComposerField
          v-if="!isConversationPage"
          v-model:draft="draft"
          v-model:confirmed="confirmed"
          v-model:delivery-mode="deliveryMode"
          v-model:agent-picker-open="agentPickerOpen"
          v-model:handoff="fieldHandoff"
          :can-ask="canAsk"
          :interacting="composerOpen"
          :inline-permission="inlinePermission"
          :rail-page="railPage"
          :pill="pillElement"
          :attachments="attachments"
          @menu-open="menuOpen = $event"
          @submit="submit"
          @dictating="dictating = $event"
        />
        <div
          v-else-if="expanded && !flow.active && !inlinePermission"
          class="flex min-w-0 flex-1 items-center gap-1 overflow-hidden"
          data-testid="action-bar-conversation-tools"
        >
          <span class="mx-0.5 h-4 w-px shrink-0 bg-line" aria-hidden="true" />
          <button
            type="button"
            class="h-7 shrink-0 cursor-pointer rounded-full px-2.5 text-tiny font-medium transition-colors"
            :class="
              feed.screen.kind === 'channel' && feed.screen.channel === GENERAL_CHANNEL_NAME
                ? 'bg-surface-2 text-ink shadow-seg'
                : 'text-muted hover:bg-hover hover:text-ink'
            "
            :title="t('team.conversationBar.general')"
            @click="feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })"
          >
            {{ t('team.conversationBar.general') }}
          </button>
          <template v-if="quickThreads.length > 0">
            <span class="mx-0.5 h-4 w-px shrink-0 bg-line max-md:hidden" aria-hidden="true" />
            <div class="hidden min-w-0 items-center gap-1 overflow-hidden md:flex">
              <button
                v-for="thread in quickThreads"
                :key="thread.itemId"
                type="button"
                class="inline-flex h-7 min-w-14 max-w-36 shrink cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-tiny font-medium transition-colors"
              :class="
                feed.screen.kind === 'thread' && feed.screen.itemId === thread.itemId
                  ? 'border-ink/25 bg-surface-2 text-ink shadow-seg'
                  : 'border-line/70 bg-surface/70 text-muted hover:bg-hover hover:text-ink'
              "
              :title="thread.title"
              @click="feed.showScreen({ kind: 'thread', itemId: thread.itemId })"
            >
              <span
                class="size-1.5 shrink-0 rounded-full"
                :class="
                  thread.status === 'working'
                    ? 'bg-accent motion-safe:animate-pulse'
                    : thread.status === 'needs-you'
                      ? 'bg-danger'
                      : thread.status === 'idle'
                        ? 'bg-warn'
                        : 'bg-ok'
                "
                aria-hidden="true"
              />
                <span class="truncate">{{ thread.title }}</span>
              </button>
            </div>
          </template>
          <span class="mx-0.5 h-4 w-px shrink-0 bg-line" aria-hidden="true" />
          <button
            type="button"
            class="inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-full border border-ink bg-ink px-2.5 text-tiny font-medium text-bg transition-opacity hover:opacity-90"
            :title="t('team.conversationBar.newRequest')"
            @click="emit('compose', 'feature')"
          >
            <span>+ {{ t('team.conversationBar.newRequest') }}</span>
          </button>
        </div>
        <MemorySuggestionsButton v-model:open="memoryOpen" />
        <DecisionsButton :expanded="expanded" />
        <QueueButton v-model:open="queueOpen" />
      </template>
    </motion.form>
  </div>
  <PromptEditorModal
    v-model:draft="draft"
    :open="promptModalOpen"
    @close="promptModalOpen = false"
    @submit="promptModalOpen = false; submit()"
  />
  <OfflineNotice />
</template>
