<script setup lang="ts">
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../ui/handDrawn'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { useRestoreFocus } from '../../ui/useRestoreFocus'
import { createBacklogItem } from './backlogApi'
import {
  acceptCardReview,
  getCardDiff,
  returnCardWithComments,
  type CardDiffReport,
  type DiffLineComment,
  type DiffScope,
} from './cardDeliveryApi'

const props = defineProps<{
  open: boolean
  projectId: number
  itemId: string
  itemTitle: string
  canReviewActions: boolean
}>()

const emit = defineEmits<{
  close: []
  returned: []
  accepted: []
  cardCreated: []
}>()

const { t } = useI18n()
useRestoreFocus(() => props.open)

const scope = ref<DiffScope>('card')
const report = ref<CardDiffReport | null>(null)
const selectedPath = ref<string | null>(null)
const loading = ref(false)
const submitting = ref(false)
const errorText = ref<string | null>(null)
const comments = ref<DiffLineComment[]>([])
const activeLine = ref<{ path: string; line: number } | null>(null)
const draftText = ref('')

const scopes: { id: DiffScope; labelKey: string }[] = [
  { id: 'last_turn', labelKey: 'delivery.diff.scopeLastTurn' },
  { id: 'card', labelKey: 'delivery.diff.scopeCard' },
  { id: 'branch_vs_main', labelKey: 'delivery.diff.scopeBranch' },
]

const selectedFile = computed(() => {
  if (!report.value || report.value.files.length === 0) return null
  return (
    report.value.files.find((f) => f.path === selectedPath.value) ??
    report.value.files[0]
  )
})

const patchLines = computed(() => {
  if (!selectedFile.value?.patch) return []
  return selectedFile.value.patch.split('\n').map((text, idx) => ({
    line: idx + 1,
    text,
    isAdd: text.startsWith('+') && !text.startsWith('+++'),
    isDel: text.startsWith('-') && !text.startsWith('---'),
    isHunk: text.startsWith('@@'),
  }))
})

async function loadDiff() {
  if (!props.open) return
  loading.value = true
  errorText.value = null
  try {
    const res = await getCardDiff(props.projectId, props.itemId, scope.value)
    report.value = res
    selectedPath.value = res.files[0]?.path ?? null
  } catch (err) {
    errorText.value = err instanceof Error ? err.message : String(err)
  } finally {
    loading.value = false
  }
}

watch(
  () => [props.open, props.itemId, scope.value] as const,
  ([isOpen]) => {
    if (isOpen) {
      void loadDiff()
    }
  },
  { immediate: true },
)

function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.open) {
    event.stopPropagation()
    emit('close')
  }
}

onMounted(() => window.addEventListener('keydown', handleKeydown))
onUnmounted(() => window.removeEventListener('keydown', handleKeydown))

function openLineComment(path: string, line: number) {
  activeLine.value = { path, line }
  draftText.value = ''
}

function addDraftComment() {
  if (!activeLine.value || !draftText.value.trim()) return
  comments.value = [
    ...comments.value,
    {
      path: activeLine.value.path,
      line: activeLine.value.line,
      text: draftText.value.trim(),
    },
  ]
  activeLine.value = null
  draftText.value = ''
}

function removeComment(index: number) {
  comments.value = comments.value.filter((_, i) => i !== index)
}

async function turnIntoCard(comment: DiffLineComment, index: number) {
  try {
    await createBacklogItem(props.projectId, {
      title: `${comment.text.slice(0, 72)} (${comment.path}:${comment.line})`,
      description: `Originado de comentário no diff de ${props.itemId} em \`${comment.path}:${comment.line}\`:\n\n${comment.text}`,
      origin: 'usuario',
      links: [],
    })
    removeComment(index)
    emit('cardCreated')
  } catch (err) {
    errorText.value = err instanceof Error ? err.message : String(err)
  }
}

async function sendBackToAuthor() {
  if (comments.value.length === 0 || submitting.value) return
  submitting.value = true
  errorText.value = null
  try {
    await returnCardWithComments(props.projectId, props.itemId, comments.value)
    comments.value = []
    emit('returned')
    emit('close')
  } catch (err) {
    errorText.value = err instanceof Error ? err.message : String(err)
  } finally {
    submitting.value = false
  }
}

async function acceptReview() {
  if (submitting.value) return
  submitting.value = true
  errorText.value = null
  try {
    await acceptCardReview(props.projectId, props.itemId)
    emit('accepted')
    emit('close')
  } catch (err) {
    errorText.value = err instanceof Error ? err.message : String(err)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
      @mousedown.self="emit('close')"
    >
      <section
        role="dialog"
        aria-modal="true"
        class="flex h-[82vh] max-h-[90vh] w-full max-w-5xl flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
      >
        <header class="flex flex-wrap items-center justify-between gap-2 border-b border-line px-5 py-3.5">
          <div class="flex min-w-0 items-center gap-3">
            <h2 class="truncate text-control font-bold text-ink">
              {{ t('delivery.diff.title', { id: itemId }) }}
            </h2>
            <span v-if="report" class="shrink-0 whitespace-nowrap font-mono text-caption text-muted">
              +{{ report.totalAdditions }} / -{{ report.totalDeletions }}
            </span>
          </div>
          <div class="flex flex-wrap items-center gap-1.5">
            <button
              v-for="item in scopes"
              :key="item.id"
              type="button"
              class="cursor-pointer rounded-md px-2.5 py-1 text-caption transition-colors"
              :class="scope === item.id ? 'bg-accent text-accent-ink' : 'bg-surface-2 text-muted hover:text-ink'"
              @click="scope = item.id"
            >
              {{ t(item.labelKey) }}
            </button>
            <UiButton size="sm" variant="quiet" @press="emit('close')">
              {{ t('common.close') }}
            </UiButton>
          </div>
        </header>

        <div class="flex min-h-0 flex-1 flex-col md:flex-row">
          <aside class="max-h-48 shrink-0 overflow-y-auto border-b border-line bg-surface-2 p-2 md:max-h-none md:w-64 md:border-r md:border-b-0">
          <p v-if="loading" class="p-2 text-caption text-muted">{{ t('delivery.diff.loading') }}</p>
          <p v-else-if="report?.reason" class="p-2 text-caption text-muted">{{ report.reason }}</p>
          <p v-else-if="!report?.files.length" class="p-2 text-caption text-muted">
            {{ t('delivery.diff.empty') }}
          </p>
          <button
            v-for="file in report?.files ?? []"
            :key="file.path"
            type="button"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left text-caption transition-colors"
            :class="selectedFile?.path === file.path ? SELECTED_ROW_CLASSES : 'text-muted hover:bg-surface-2 hover:text-ink'"
            @click="selectedPath = file.path"
          >
            <span class="truncate font-mono">{{ file.path }}</span>
            <span class="shrink-0 font-mono text-tiny">
              <span class="text-ok">+{{ file.additions }}</span>
              <span class="ml-1 text-danger">-{{ file.deletions }}</span>
            </span>
            <UiSelectionMark v-if="selectedFile?.path === file.path" />
          </button>
        </aside>

        <main class="flex min-w-0 flex-1 flex-col overflow-hidden">
          <div v-if="errorText" class="border-b border-line bg-danger/10 px-4 py-2 text-caption text-danger">
            {{ errorText }}
          </div>
          <div class="min-h-0 flex-1 overflow-auto p-3 font-mono text-small">
            <template v-if="selectedFile">
              <div
                v-for="entry in patchLines"
                :key="entry.line"
                class="group flex items-start gap-2 rounded-sm px-1.5 py-0.5 hover:bg-surface-2"
                :class="{
                  'bg-ok/10 text-ink': entry.isAdd,
                  'bg-danger/10 text-ink': entry.isDel,
                  'bg-surface-2 text-accent': entry.isHunk,
                }"
              >
                <button
                  type="button"
                  class="w-10 shrink-0 cursor-pointer select-none text-right text-muted hover:text-accent"
                  :title="t('delivery.diff.addComment')"
                  @click="openLineComment(selectedFile.path, entry.line)"
                >
                  {{ entry.line }}
                </button>
                <pre class="min-w-0 flex-1 whitespace-pre-wrap break-all">{{ entry.text }}</pre>
              </div>
            </template>
          </div>

          <div
            v-if="activeLine"
            class="border-t border-line bg-surface-2 p-3"
          >
            <div class="mb-1.5 flex items-center justify-between text-caption text-muted">
              <span class="font-mono">{{ activeLine.path }}:{{ activeLine.line }}</span>
              <button type="button" class="cursor-pointer hover:text-ink" @click="activeLine = null">
                {{ t('common.cancel') }}
              </button>
            </div>
            <div class="flex gap-2">
              <input
                v-model="draftText"
                type="text"
                class="flex-1 rounded-md border border-line bg-surface px-2.5 py-1.5 text-caption text-ink focus:border-accent focus:outline-none"
                :placeholder="t('delivery.diff.commentPlaceholder')"
                @keydown.enter.prevent="addDraftComment"
              />
              <UiButton size="sm" variant="primary" :disabled="!draftText.trim()" @press="addDraftComment">
                {{ t('delivery.diff.saveDraft') }}
              </UiButton>
            </div>
          </div>

          <div v-if="comments.length > 0" class="max-h-36 overflow-y-auto border-t border-line bg-surface-2 p-3">
            <p class="mb-1.5 text-caption font-medium text-ink">
              {{ t('delivery.diff.draftComments', { count: comments.length }) }}
            </p>
            <div
              v-for="(comment, index) in comments"
              :key="`${comment.path}:${comment.line}:${index}`"
              class="mb-1.5 flex items-center justify-between gap-2 rounded-sm border border-line bg-surface px-2.5 py-1.5 text-caption"
            >
              <div class="min-w-0 flex-1">
                <span class="font-mono text-accent">{{ comment.path }}:{{ comment.line }}</span>
                <span class="ml-2 text-ink">{{ comment.text }}</span>
              </div>
              <div class="flex shrink-0 items-center gap-1.5">
                <UiButton size="sm" variant="quiet" @press="void turnIntoCard(comment, index)">
                  {{ t('delivery.diff.turnIntoCard') }}
                </UiButton>
                <UiButton size="sm" variant="quiet" @press="removeComment(index)">
                  {{ t('common.remove') }}
                </UiButton>
              </div>
            </div>
          </div>
        </main>
      </div>

      <footer class="flex flex-wrap items-center justify-between gap-2 border-t border-line px-5 py-3">
        <span class="min-w-0 truncate text-caption text-muted">
          {{ itemTitle }}
        </span>
        <div class="flex shrink-0 items-center gap-2">
          <UiButton
            size="sm"
            variant="danger"
            :disabled="!canReviewActions || comments.length === 0 || submitting"
            @press="void sendBackToAuthor()"
          >
            {{ t('delivery.diff.returnToAuthor') }}
          </UiButton>
          <UiButton
            size="sm"
            variant="approve"
            :disabled="!canReviewActions || submitting"
            @press="void acceptReview()"
          >
            {{ t('delivery.diff.accept') }}
          </UiButton>
        </div>
      </footer>
      </section>
    </div>
  </Teleport>
</template>
