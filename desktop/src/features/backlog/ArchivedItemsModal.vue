<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { listArchivedBacklogItems, restoreBacklogItem } from './backlogApi'
import type { BacklogItem } from './backlogTypes'
import { useBacklog } from './useBacklog'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const projects = useProjects()
const backlog = useBacklog()
const feed = useFeed()

const items = ref<BacklogItem[]>([])
const loading = ref(false)
const restoringId = ref<string | null>(null)
const query = ref('')
const dialogRef = ref<HTMLElement | null>(null)
let previousFocus: HTMLElement | null = null

const filteredItems = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return items.value
  return items.value.filter(
    (item) =>
      item.id.toLowerCase().includes(q) ||
      (item.publicId ?? '').toLowerCase().includes(q) ||
      item.title.toLowerCase().includes(q),
  )
})

async function loadArchived(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined) {
    items.value = []
    return
  }
  loading.value = true
  try {
    items.value = await listArchivedBacklogItems(projectId)
  } catch (error) {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
    items.value = []
  } finally {
    loading.value = false
  }
}

async function restore(item: BacklogItem): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined || restoringId.value !== null) return
  restoringId.value = item.id
  try {
    await restoreBacklogItem(projectId, item.id)
    items.value = items.value.filter((current) => current.id !== item.id)
    await backlog.load(projectId)
  } catch (error) {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  } finally {
    restoringId.value = null
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && props.open) {
    event.stopPropagation()
    emit('close')
  }
}

function restoreFocus(): void {
  previousFocus?.focus()
  previousFocus = null
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
      query.value = ''
      void loadArchived()
      window.addEventListener('keydown', onKeydown)
      requestAnimationFrame(() => dialogRef.value?.focus())
    } else {
      window.removeEventListener('keydown', onKeydown)
      restoreFocus()
    }
  },
)

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  restoreFocus()
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
      @mousedown.self="emit('close')"
    >
      <div
        ref="dialogRef"
        role="dialog"
        aria-modal="true"
        :aria-label="t('backlog.archived.title')"
        tabindex="-1"
        class="flex max-h-[80vh] w-full max-w-2xl flex-col gap-3 rounded-md border border-line bg-surface p-5 shadow-paper outline-none"
        data-testid="archived-items-modal"
      >
        <header class="flex items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2">
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 text-muted" aria-hidden="true">
              <rect x="1.8" y="2.5" width="12.4" height="3.2" rx="0.8" />
              <path d="M3 5.7v7.1c0 .5.4.9.9.9h8.2c.5 0 .9-.4.9-.9V5.7" />
              <path d="M6.3 8.8h3.4" />
            </svg>
            <h2 class="text-balance text-card-title font-semibold text-ink">{{ t('backlog.archived.title') }}</h2>
            <span class="rounded-full bg-surface-2 px-2 py-0.5 text-caption text-muted tabular-nums">
              {{ items.length }}
            </span>
          </div>
          <UiCloseButton @press="emit('close')" />
        </header>

        <input
          v-model="query"
          type="search"
          :placeholder="t('backlog.archived.searchPlaceholder')"
          :aria-label="t('backlog.archived.searchPlaceholder')"
          :class="`h-8 w-full rounded-md border border-line bg-paper px-3 text-caption text-ink placeholder:text-muted ${INK_FOCUS_CLASSES}`"
          data-testid="archived-search"
        />

        <div class="min-h-40 flex-1 overflow-y-auto pr-1">
          <UiSkeleton v-if="loading" class="h-24 w-full" />
          <UiEmpty
            v-else-if="filteredItems.length === 0"
            :title="query.trim() ? t('backlog.archived.emptyFiltered') : t('backlog.archived.empty')"
          />
          <ul v-else class="flex flex-col gap-2">
            <li
              v-for="item in filteredItems"
              :key="item.id"
              class="flex items-center justify-between gap-3 rounded-md border border-line bg-paper px-3 py-2"
              :data-archived-item="item.id"
            >
              <div class="flex min-w-0 flex-col gap-0.5">
                <div class="flex items-center gap-2">
                  <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-bold text-ink">
                    {{ item.publicId ?? item.id }}
                  </span>
                  <span v-if="item.column" class="shrink-0 text-tiny text-muted">{{ item.column }}</span>
                </div>
                <span class="truncate text-label font-medium text-ink">{{ item.title }}</span>
              </div>
              <UiButton
                variant="quiet"
                size="sm"
                :disabled="restoringId !== null"
                data-testid="archived-restore"
                @press="restore(item)"
              >
                {{ restoringId === item.id ? t('backlog.archived.restoring') : t('backlog.archived.restore') }}
              </UiButton>
            </li>
          </ul>
        </div>
      </div>
    </div>
  </Teleport>
</template>
