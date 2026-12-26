<script setup lang="ts">
import { Plus, X } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import UiInput from '../../../ui/UiInput.vue'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { DEFAULT_COLUMN, type BacklogItem, type Sprint } from '../backlogTypes'
import { useBacklog } from '../useBacklog'

const MAX_SUGGESTIONS = 8

const props = defineProps<{
  milestone: Sprint
  busy: boolean
}>()

const { t } = useI18n()
const backlog = useBacklog()
const query = ref('')
const updatingId = ref<string | null>(null)

const isClosed = computed(() => props.milestone.status === 'encerrada')

const topLevelItems = computed(() => backlog.items.filter((item) => !item.parent))

const linkedCards = computed(() =>
  topLevelItems.value.filter((item) => item.sprintId === props.milestone.id),
)

const availableCards = computed(() => {
  const search = query.value.trim().toLowerCase()
  const candidates = topLevelItems.value.filter((item) => item.sprintId !== props.milestone.id)
  if (!search) {
    // Prioriza cards sem milestone e ainda não concluídos.
    return [...candidates]
      .sort((a, b) => {
        const aUnassigned = a.sprintId ? 1 : 0
        const bUnassigned = b.sprintId ? 1 : 0
        if (aUnassigned !== bUnassigned) return aUnassigned - bUnassigned
        const aDone = (a.column ?? DEFAULT_COLUMN) === 'Done' ? 1 : 0
        const bDone = (b.column ?? DEFAULT_COLUMN) === 'Done' ? 1 : 0
        return aDone - bDone
      })
      .slice(0, MAX_SUGGESTIONS)
  }
  return candidates
    .filter((item) => {
      const code = (item.publicId ?? item.id).toLowerCase()
      return code.includes(search) || item.title.toLowerCase().includes(search)
    })
    .slice(0, MAX_SUGGESTIONS)
})

function cardCode(item: BacklogItem): string {
  return item.publicId ?? item.id
}

async function linkCard(item: BacklogItem): Promise<void> {
  if (props.busy || updatingId.value || isClosed.value) return
  updatingId.value = item.id
  try {
    await backlog.setItemSprint(item.id, props.milestone.id)
  } finally {
    updatingId.value = null
  }
}

async function unlinkCard(item: BacklogItem): Promise<void> {
  if (props.busy || updatingId.value) return
  updatingId.value = item.id
  try {
    await backlog.setItemSprint(item.id, null)
  } finally {
    updatingId.value = null
  }
}
</script>

<template>
  <div class="mt-1 flex flex-col gap-3 rounded-sm border border-line bg-surface p-3" data-testid="milestone-cards-drawer">
    <div class="flex flex-col gap-1.5">
      <span class="text-tiny font-semibold uppercase tracking-wide text-muted">
        {{ t('backlog.sprints.cardsLinkedTitle') }} ({{ linkedCards.length }})
      </span>
      <p v-if="linkedCards.length === 0" class="text-caption text-muted">
        {{ t('backlog.sprints.cardsEmpty') }}
      </p>
      <ul v-else class="flex max-h-44 flex-col gap-1 overflow-y-auto">
        <li
          v-for="item in linkedCards"
          :key="item.id"
          class="flex items-center justify-between gap-2 rounded-sm border border-line bg-bg px-2.5 py-1.5"
        >
          <div class="flex min-w-0 flex-1 items-center gap-2">
            <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-semibold text-ink">
              {{ cardCode(item) }}
            </span>
            <span class="min-w-0 flex-1 truncate text-caption text-ink" :title="item.title">
              {{ item.title }}
            </span>
            <span
              class="shrink-0 rounded-sm border border-line bg-surface px-1.5 py-0.5 text-tiny"
              :class="(item.column ?? DEFAULT_COLUMN) === 'Done' ? 'text-ok' : 'text-muted'"
            >
              {{ item.column ?? DEFAULT_COLUMN }}
            </span>
          </div>
          <button
            v-if="!isClosed"
            type="button"
            :disabled="busy || updatingId === item.id"
            :aria-label="t('backlog.sprints.unlinkCardAria', { title: item.title })"
            :class="`inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-danger disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`"
            @click="unlinkCard(item)"
          >
            <UiIcon :icon="X" :size="13" />
          </button>
        </li>
      </ul>
    </div>

    <div v-if="!isClosed" class="flex flex-col gap-2 border-t border-line pt-2.5">
      <UiInput
        v-model="query"
        type="search"
        :placeholder="t('backlog.sprints.addCardsPlaceholder')"
        :disabled="busy"
        data-testid="milestone-card-search"
      />
      <p v-if="availableCards.length === 0" class="text-caption text-muted">
        {{ t('backlog.sprints.noAvailableCards') }}
      </p>
      <ul v-else class="flex max-h-40 flex-col gap-1 overflow-y-auto">
        <li
          v-for="item in availableCards"
          :key="item.id"
          class="flex items-center justify-between gap-2 rounded-sm border border-transparent px-2 py-1 hover:border-line hover:bg-bg"
        >
          <div class="flex min-w-0 flex-1 items-center gap-2">
            <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-semibold text-muted">
              {{ cardCode(item) }}
            </span>
            <span class="min-w-0 flex-1 truncate text-caption text-ink" :title="item.title">
              {{ item.title }}
            </span>
            <span v-if="item.sprintId" class="hidden shrink-0 truncate text-tiny text-faint sm:inline">
              {{ backlog.sprintById(item.sprintId)?.name }}
            </span>
          </div>
          <button
            type="button"
            :disabled="busy || updatingId === item.id"
            :class="`inline-flex h-6 shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 text-tiny font-medium text-ink hover:bg-hover disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`"
            @click="linkCard(item)"
          >
            <UiIcon :icon="Plus" :size="11" />
            <span>{{ t('backlog.sprints.addCardsAction') }}</span>
          </button>
        </li>
      </ul>
    </div>
  </div>
</template>
