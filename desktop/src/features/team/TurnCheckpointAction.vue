<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { useFeed } from './useFeed'
import { agentName } from './agents'
import {
  cachedTurnCheckpoints,
  loadTurnCheckpoints,
  previewTurnCheckpoint,
  restoreTurnCheckpoint,
  type TurnCheckpointPreview,
} from './turnCheckpointApi'

const props = defineProps<{
  projectId: number
  cardId: string
  messageTime: number
}>()

const { t } = useI18n()
const feed = useFeed()

const open = ref(false)
const loading = ref(false)
const restoring = ref(false)
const errorMessage = ref<string | null>(null)
const restoredDone = ref(false)
const preview = ref<TurnCheckpointPreview | null>(null)
const rootRef = ref<HTMLElement | null>(null)

const checkpoints = computed(() => cachedTurnCheckpoints(props.projectId, props.cardId))

const matchedCheckpoint = computed(() => {
  const msgSecs = Math.floor(props.messageTime / 1000)
  // list_turn_checkpoints vem ordenado do mais recente para o mais antigo
  return checkpoints.value.find((ckpt) => ckpt.createdAt <= msgSecs + 2) ?? null
})

const activeAgentOnCard = computed(() => {
  const entry = Object.entries(feed.states).find(
    ([agent, state]) =>
      (state === 'thinking' || state === 'sending') &&
      (feed.stateItem[agent] === props.cardId ||
        (feed.stateItem[agent]?.startsWith(`${props.cardId}.`) ?? false)) &&
      feed.lastProject[agent] === props.projectId,
  )
  return entry ? agentName(entry[0]) : null
})

const buttonDisabled = computed(() => Boolean(activeAgentOnCard.value) || restoring.value)
const buttonTitle = computed(() => {
  if (activeAgentOnCard.value) {
    return t('checkpoints.agentBusyReason', { agent: activeAgentOnCard.value })
  }
  return t('checkpoints.revertBeforeTurn')
})

watch(
  () => [props.projectId, props.cardId] as const,
  ([projectId, cardId]) => {
    void loadTurnCheckpoints(projectId, cardId)
  },
  { immediate: true },
)

function closePopover() {
  open.value = false
  errorMessage.value = null
}

function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && open.value) {
    event.stopPropagation()
    closePopover()
  }
}

function handleOutsideClick(event: MouseEvent) {
  if (open.value && rootRef.value && !rootRef.value.contains(event.target as Node)) {
    closePopover()
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
  window.addEventListener('mousedown', handleOutsideClick)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  window.removeEventListener('mousedown', handleOutsideClick)
})

async function openConfirm() {
  if (!matchedCheckpoint.value || buttonDisabled.value) return
  if (open.value) {
    closePopover()
    return
  }
  open.value = true
  loading.value = true
  errorMessage.value = null
  try {
    preview.value = await previewTurnCheckpoint(
      props.projectId,
      matchedCheckpoint.value.refName,
      props.cardId,
    )
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : String(error)
  } finally {
    loading.value = false
  }
}

async function confirmRestore() {
  if (!matchedCheckpoint.value || restoring.value) return
  restoring.value = true
  errorMessage.value = null
  try {
    await restoreTurnCheckpoint(props.projectId, matchedCheckpoint.value.refName, props.cardId)
    restoredDone.value = true
    open.value = false
    setTimeout(() => {
      restoredDone.value = false
    }, 2500)
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : String(error)
  } finally {
    restoring.value = false
  }
}
</script>

<template>
  <span v-if="matchedCheckpoint" ref="rootRef" class="relative inline-flex items-center">
    <button
      type="button"
      :disabled="buttonDisabled"
      :title="buttonTitle"
      :aria-label="buttonTitle"
      data-testid="message-revert-checkpoint-btn"
      class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-1 py-0.5 text-[11px] text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100 disabled:cursor-not-allowed disabled:opacity-50"
      @click.stop="void openConfirm()"
    >
      <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M3 6h6a4 4 0 1 1 0 8H7" />
        <path d="M5.5 3.5 3 6l2.5 2.5" />
      </svg>
      <span v-if="restoredDone" class="text-ok">{{ t('checkpoints.restored') }}</span>
    </button>

    <div
      v-if="open"
      class="absolute bottom-full left-0 z-30 mb-1.5 w-64 rounded-md border border-line bg-surface p-2.5 shadow-paper"
      role="dialog"
      @click.stop
    >
      <p v-if="loading" class="text-caption text-muted">{{ t('checkpoints.checkingFiles') }}</p>
      <p v-else-if="errorMessage" class="text-caption text-danger">{{ errorMessage }}</p>
      <template v-else-if="preview">
        <p v-if="preview.agentBusy" class="text-caption text-danger">
          {{ t('checkpoints.agentBusyReason', { agent: preview.busyAgent ?? '' }) }}
        </p>
        <p v-else class="text-caption text-ink">
          {{ t('checkpoints.confirmRestore', { count: preview.filesCount }) }}
        </p>
      </template>
      <div class="mt-2 flex justify-end gap-1.5">
        <UiButton size="sm" variant="quiet" @press="closePopover">
          {{ t('common.cancel') }}
        </UiButton>
        <UiButton
          v-if="preview && !preview.agentBusy && !errorMessage"
          size="sm"
          variant="primary"
          :disabled="restoring"
          data-testid="confirm-restore-checkpoint-btn"
          @press="void confirmRestore()"
        >
          {{ restoring ? t('checkpoints.restoring') : t('checkpoints.confirmAction') }}
        </UiButton>
      </div>
    </div>
  </span>
</template>
