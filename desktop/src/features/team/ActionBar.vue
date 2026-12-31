<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, type ComponentPublicInstance } from 'vue'
import { useI18n } from 'vue-i18n'
import { motion } from 'motion-v'
import type { ComposeSize } from './pageActions'
import { useConnection } from './useConnection'
import { useActiveTurns } from './useActiveTurns'
import { useFeed } from './useFeed'
import { useFlow } from './useFlow'
import { useTeamStatus } from './useTeamStatus'
import { useRequests } from './useRequests'
import { useDecisions } from '../decisions/useDecisions'
import { useAgentControl } from '../panel/useAgentControl'
import { useUsageLimit } from '../usage/useUsageLimit'
import { useGlobalWork } from '../workHub/now/useGlobalWork'
import { useAppPreferences } from '../settings/useAppPreferences'
import PermissionInline from './PermissionInline.vue'
import PausedAgents from './PausedAgents.vue'
import UsageLimitNotice from './UsageLimitNotice.vue'
import FlowSteps from './FlowSteps.vue'
import BarNotices from './bar/BarNotices.vue'
import { useErrorNotices } from '../balloon/useErrorNotices'
import PanelShell from '../panel/PanelShell.vue'
import { BAR_COLLAPSE_TOTAL_MS, BAR_ELEVATED_WRAP_CLASSES, BAR_FADE_ABOVE_SCROLLBAR_CLASSES, BAR_FADE_CLASSES, BAR_FADE_EDGE_CLASSES, BAR_POPUPS_CLASSES, BAR_PROTOTYPE_WRAP_CLASSES, BAR_SPRING, BAR_WRAP_CLASSES, PILL_CLASSES, PILL_ULTRA_CLASSES, PILL_WRAPPING_CLASSES } from './bar/barClasses'
import { useProjectPages } from '../../shell/pagesIsland/useProjectPages'
import { useNavigation } from '../../shell/useNavigation'
import { useShellLayout } from '../../shell/useShellLayout'
import { usePrototypeEditor } from '../prototype/usePrototypeEditor'
import ComposerField from './bar/ComposerField.vue'
import type { FieldSelection } from './bar/composerFocus'
import PromptEditorModal from './bar/PromptEditorModal.vue'
import { wantsExpandedComposer } from './bar/expandedDraft'
import { usePromptDecision } from './usePromptDecision'
import EconomyModeSelector from './bar/EconomyModeSelector.vue'
import ExecutionModeSelector from './bar/ExecutionModeSelector.vue'
import ThreadStepsBar from './bar/ThreadStepsBar.vue'
import type { TaskCardSnapshot } from './taskCard/taskCardApi'
import DecisionsButton from './bar/DecisionsButton.vue'
import GlobalStatus from './bar/GlobalStatus.vue'
import PendingQuoteMention from './PendingQuoteMention.vue'
import MemorySuggestionsButton from './bar/MemorySuggestionsButton.vue'
import OfflineNotice from './bar/OfflineNotice.vue'
import QueueButton from './bar/QueueButton.vue'
import StatusRing from './bar/StatusRing.vue'
import { useLearningSuggestions } from '../memory/useLearningSuggestions'
import { useComposerSubmit } from './bar/useComposerSubmit'
import { hasComposerContent, showsInlinePermission } from './bar/inlinePermission'
import { useInlinePermissions } from './bar/useInlinePermissions'
import { usePageActions } from './bar/usePageActions'
import { useBarHover } from './bar/useBarHover'
import { useBarPlacement } from './bar/useBarPlacement'
import { useBarPopovers } from './bar/useBarPopovers'
import { pillWidthClassOf } from './bar/pillWidth'
import { useThreadSteps } from './bar/useThreadSteps'
import { ENDED_PHASES } from './taskCard/taskCardApi'
import { listenFileDrops } from '../attachments/windowFileDrops'
import SubActionsBar from './bar/SubActionsBar.vue'
import { setBarStackSlot } from './bar/barStackSlot'
import { useVoiceCallStore } from './bar/voiceCall/useVoiceCallStore'
import MicrophoneSilencePopover from '../transcription/MicrophoneSilencePopover.vue'
import VoiceCallCard from './bar/voiceCall/VoiceCallCard.vue'
import VoiceCallIsland from './bar/voiceCall/VoiceCallIsland.vue'
import StartVoiceCallButton from './bar/voiceCall/StartVoiceCallButton.vue'
import { voiceCallSession } from './bar/voiceCall/voiceCallSession'

const COLLAPSE_MS = BAR_COLLAPSE_TOTAL_MS
// Em janelas estreitas os controles ao redor do campo tomam a largura toda; menos espaço entre eles devolve o mínimo ao campo.
const NARROW_GAP_CLASS = 'max-sm:gap-1.5'
// Abaixo de sm a coluna do trilho deixaria a pílula estreita demais para os controles: ela passa a ocupar a janela com 16 px de margem.
const NARROW_WRAP_CLASS = 'max-sm:left-4 max-sm:right-4'
// Coluna: a SubActionsBar fica acima da pílula e conta na altura que os popups usam para se ancorar.
const STACK_CLASS = 'flex-col items-center gap-2'

const props = defineProps<{
  docked?: boolean
  stepsCard?: TaskCardSnapshot | null
  roomId?: string | null
  // Pasta escolhida no compositor da conversa livre: a chamada iniciada aqui trabalha nela.
  roomCwd?: string | null
}>()
const emit = defineEmits<{
  compose: [size: ComposeSize]
}>()

const { t } = useI18n()
const globalStatusOpen = ref(false)
const globalStatus = ref<InstanceType<typeof GlobalStatus> | null>(null)
const activeTurns = useActiveTurns()
const connection = useConnection()
const navigation = useNavigation()
const feed = useFeed()
const flow = useFlow()
const shellLayout = useShellLayout()
const projectPages = useProjectPages()
const prototypeEditor = usePrototypeEditor()
const hasSubActions = computed(
  () => !flow.active && (prototypeEditor.active || (shellLayout.pagesPlacement === 'subbar' && projectPages.available)),
)
const pillRef = ref<ComponentPublicInstance | null>(null)
const pillElement = computed(() => pillRef.value?.$el ?? null)
const { draft, confirmed, deliveryMode, attachments, submit } = useComposerSubmit()
const { thinking: decisionThinking, result: decisionResult } = usePromptDecision(() => draft.value)
const { hovered, onPointerEnter, onPointerLeave } = useBarHover(() => pillElement.value)
const collapsing = ref(false)
let collapseTimer: ReturnType<typeof setTimeout> | undefined
const focusWithin = ref(false)
const { queueOpen, memoryOpen, menuOpen, modeOpen, agentPickerOpen, decisionsCrowded } = useBarPopovers()
const fieldHandoff = ref<FieldSelection | null>(null)
const promptModalOpen = ref(false)
const dictating = ref(false)
const voiceCall = useVoiceCallStore()
const { railPage } = usePageActions((size) => emit('compose', size))

const { overPrototype } = useBarPlacement()
const isConversationPage = computed(() => props.docked || (railPage.value === 'work-hub' && !overPrototype.value))
// A conversa ao lado do protótipo já recebe os arquivos soltos na janela; a barra não os anexa de novo.
const conversationTakesDrops = computed(() => props.docked || railPage.value === 'work-hub' || navigation.conversationOpen)
// A faixa atravessa a página inteira: com a barra no panel, ela cobriria o compositor da conversa.
const showsFade = computed(() => connection.online && !props.docked && !isConversationPage.value && !overPrototype.value)
const fadeEdgeClasses = computed(() => (railPage.value === 'backlog' ? BAR_FADE_ABOVE_SCROLLBAR_CLASSES : BAR_FADE_EDGE_CLASSES))
const wrapClasses = computed(() => {
  if (props.docked) return 'relative z-40 flex w-full flex-col items-center gap-1.5'
  if (overPrototype.value) return [BAR_PROTOTYPE_WRAP_CLASSES, STACK_CLASS]
  return [hasSubActions.value ? BAR_WRAP_CLASSES : BAR_ELEVATED_WRAP_CLASSES, NARROW_WRAP_CLASS, STACK_CLASS]
})
const hasDraft = computed(() => hasComposerContent(draft.value, attachments.attachments.value.length, confirmed.value.size))
const activeDraft = computed(() => !isConversationPage.value && hasDraft.value)
const interacting = computed(
  () =>
    activeDraft.value ||
    hovered.value ||
    focusWithin.value ||
    menuOpen.value ||
    queueOpen.value ||
    memoryOpen.value ||
    modeOpen.value ||
    globalStatusOpen.value ||
    agentPickerOpen.value ||
    promptModalOpen.value ||
    dictating.value ||
    decisions.open ||
    voiceCall.target !== null,
)
const { permissions: inlinePermissions, hide: hideInlinePermissions } = useInlinePermissions(() => props.docked)
const inlinePermission = computed(() =>
  showsInlinePermission({
    flowActive: flow.active,
    pendingCount: inlinePermissions.value.length,
    hasContent: activeDraft.value,
  }),
)
const prefs = useAppPreferences()
// Sempre aberta vale para a pílula inteira: largura, campo de texto e controles, sem passar pelo modo compacto.
const composerOpen = computed(() => prefs.actionBarMode === 'always-open' || interacting.value)
const threadSteps = useThreadSteps(() => props.stepsCard, () => props.roomId)
// Na thread com execução ou plano, a barra fica estendida: recolhida, o resumo dos comandos espreme a etapa ativa.
const pinnedByThread = computed(
  () =>
    props.docked &&
    (threadSteps.value.length > 0 || (!!props.stepsCard && !ENDED_PHASES.has(props.stepsCard.phase))),
)
const pillExpanded = computed(() => composerOpen.value || inlinePermission.value || pinnedByThread.value)
const expanded = computed(() => flow.active || pillExpanded.value)
// O botão de decisões só existe fora do fluxo; sem ele, ou na barra compacta, o painel centraliza.
const panelAnchoredToIcon = computed(() => expanded.value && !flow.active)
const ultraExpanded = computed(
  () =>
    !isConversationPage.value &&
    !voiceCall.target &&
    !dictating.value &&
    !promptModalOpen.value &&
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
const globalWork = useGlobalWork()
const learningSuggestions = useLearningSuggestions()
useErrorNotices()
// Com layoutDependency o Motion só remede quando esta chave muda: hover, fluxo e conteúdo dos filhos entram aqui.
const layoutKey = computed(() =>
  [
    interacting.value,
    pinnedByThread.value,
    threadSteps.value.length,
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
    globalWork.needsYou.length,
    globalWork.runningElsewhere,
    ...globalWork.activePlaces.titles,
    inlinePermissions.value.length,
    feed.activeAgents.length,
    activeTurns.agents.length,
    attachments.attachments.value.length,
    attachments.saving.value,
    dictating.value,
    voiceCall.target !== null,
  ].join('|'),
)
const pillShapeClasses = computed(() => {
  if (voiceCall.target !== null) return PILL_CLASSES
  if (ultraExpanded.value) return PILL_ULTRA_CLASSES
  return inlinePermission.value ? PILL_WRAPPING_CLASSES : PILL_CLASSES
})
const pillWidthClass = computed(() =>
  pillWidthClassOf({
    voiceCall: voiceCall.target !== null,
    ultraExpanded: ultraExpanded.value,
    conversationPage: isConversationPage.value,
    expanded: expanded.value,
    pillExpanded: pillExpanded.value,
    flowActive: flow.active,
  }),
)

watch([expanded, memoryOpen], ([isExpanded, isOpen]) => {
  if (!isExpanded && isOpen) memoryOpen.value = false
})

// Sem isto o rótulo é cortado com "…" nos quadros em que a pílula já está mais estreita que o texto.
watch(pillExpanded, (active) => {
  clearTimeout(collapseTimer)
  collapsing.value = !active
  if (!active) {
    collapseTimer = setTimeout(() => (collapsing.value = false), COLLAPSE_MS)
  }
})

// O ouvinte vive o tempo do componente: a barra é desmontada offline e remontada, e um ouvinte esquecido duplicaria anexos.
let stopFileDrops: (() => void) | undefined

onMounted(() => {
  stopFileDrops = listenFileDrops({
    onDrop(files) {
      if (!conversationTakesDrops.value && connection.online) {
        void attachments.addFiles(files)
      }
    },
  })
})

onUnmounted(() => {
  stopFileDrops?.()
  clearTimeout(collapseTimer)
})

function onFocusOut(event: FocusEvent): void {
  if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) {
    focusWithin.value = false
  }
}
</script>

<template>
  <div v-if="showsFade" :class="[BAR_FADE_CLASSES, fadeEdgeClasses]" aria-hidden="true" data-testid="action-bar-fade" />
  <div
    v-if="connection.online"
    :class="wrapClasses"
  >
    <div :class="BAR_POPUPS_CLASSES" data-testid="action-bar-popups">
      <template v-if="voiceCall.target">
        <MicrophoneSilencePopover v-if="voiceCall.noSignal" inline />
        <VoiceCallCard :target="voiceCall.target" />
      </template>
      <template v-else>
        <BarNotices :docked="props.docked" />
        <PanelShell v-if="!panelAnchoredToIcon" />
      </template>
    </div>
    <div v-if="!props.docked" :ref="setBarStackSlot" class="contents" />
    <SubActionsBar />
    <motion.form
      ref="pillRef"
      layout
      :layout-dependency="layoutKey"
      :transition="BAR_SPRING"
      :class="[pillShapeClasses, NARROW_GAP_CLASS, pillWidthClass]"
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
      <VoiceCallIsland v-if="voiceCall.target && voiceCallSession" :target="voiceCall.target" :session="voiceCallSession" />
      <template v-else-if="ultraExpanded">
        <ComposerField
          v-if="!isConversationPage"
          v-model:draft="draft"
          v-model:confirmed="confirmed"
          v-model:delivery-mode="deliveryMode"
          v-model:agent-picker-open="agentPickerOpen"
          v-model:handoff="fieldHandoff"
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
              :has-draft="hasDraft"
              :decision-score="decisionResult?.score ?? null"
              :decision-thinking="decisionThinking"
              :decision-suggestion="decisionResult?.suggestions[0] ?? null"
              @open-work="globalStatus?.toggleFrom($event)"
            />
            <GlobalStatus ref="globalStatus" @toggle="globalStatusOpen = $event" />
            <ExecutionModeSelector v-model:open="modeOpen" />
            <EconomyModeSelector />
            <PausedAgents />
            <UsageLimitNotice />
            <PendingQuoteMention />
          </div>
          <div class="flex shrink-0 items-center gap-1">
            <StartVoiceCallButton v-if="!flow.active" />
            <MemorySuggestionsButton v-model:open="memoryOpen" />
            <DecisionsButton :expanded="expanded" @crowded="decisionsCrowded = $event" />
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
          :has-draft="hasDraft"
          :decision-score="decisionResult?.score ?? null"
          :decision-thinking="decisionThinking"
          :decision-suggestion="decisionResult?.suggestions[0] ?? null"
          @open-work="globalStatus?.toggleFrom($event)"
        />
        <GlobalStatus v-if="!flow.active" ref="globalStatus" @toggle="globalStatusOpen = $event" />
        <PermissionInline v-if="inlinePermission" :permissions="inlinePermissions" @hide="hideInlinePermissions" />
        <PausedAgents />
        <UsageLimitNotice />
        <FlowSteps v-if="flow.active && prefs.actionBarShowSteps" />
        <div class="flex shrink-0 items-center gap-0.5 empty:hidden">
          <ExecutionModeSelector v-if="expanded && !flow.active && !inlinePermission" v-model:open="modeOpen" />
          <EconomyModeSelector v-if="expanded && !flow.active && !inlinePermission" />
        </div>
        <PendingQuoteMention v-if="expanded" />
        <ComposerField
          v-if="!isConversationPage"
          v-model:draft="draft"
          v-model:confirmed="confirmed"
          v-model:delivery-mode="deliveryMode"
          v-model:agent-picker-open="agentPickerOpen"
          v-model:handoff="fieldHandoff"
          :interacting="composerOpen"
          :inline-permission="inlinePermission"
          :rail-page="railPage"
          :pill="pillElement"
          :attachments="attachments"
          @menu-open="menuOpen = $event"
          @submit="submit"
          @dictating="dictating = $event"
        />
        <ThreadStepsBar
          v-else-if="!flow.active && !inlinePermission"
          :steps="threadSteps"
          :card="props.stepsCard"
          :expanded="expanded"
          @new-request="emit('compose', 'feature')"
        />
        <StartVoiceCallButton v-if="expanded && !flow.active" :room-cwd="props.roomCwd" />
        <MemorySuggestionsButton v-model:open="memoryOpen" />
        <DecisionsButton :expanded="expanded" @crowded="decisionsCrowded = $event" />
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
