<script setup lang="ts">
import { ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { fetchGithubItem, listGithubItems, type GithubItem, type GithubItemKind } from './cardWorkspaceApi'

const props = defineProps<{
  projectId: number
  kind: GithubItemKind
}>()

const emit = defineEmits<{ pick: [item: GithubItem] }>()

// Número (12, #12) ou link vai direto ao item; o resto é busca do GitHub.
const DIRECT_REFERENCE = /^(#?\d+|https:\/\/github\.com\/\S+)$/
const SEARCH_CLASSES = `h-8 min-w-0 flex-1 rounded-md border border-line bg-surface px-2.5 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const RESULT_CLASSES =
  'flex w-full cursor-pointer items-start gap-2 rounded-sm px-2 py-1.5 text-left text-caption text-ink transition-colors hover:bg-hover focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent'
const NUMBER_CLASSES = 'shrink-0 font-mono text-tiny text-muted'
const LABEL_CLASSES = 'rounded-xs bg-surface-2 px-1 text-tiny text-muted'

const { t } = useI18n()
const searchId = useId()
const query = ref('')
const results = ref<GithubItem[]>([])
const loading = ref(false)
const error = ref<string | null>(null)
let requestSeq = 0

async function search(): Promise<void> {
  const seq = (requestSeq += 1)
  const text = query.value.trim()
  loading.value = true
  error.value = null
  try {
    if (DIRECT_REFERENCE.test(text)) {
      const item = await fetchGithubItem(props.projectId, text)
      if (seq === requestSeq) emit('pick', item)
      return
    }
    const found = await listGithubItems(props.projectId, props.kind, text)
    if (seq === requestSeq) results.value = found
  } catch (failure) {
    if (seq === requestSeq) error.value = failure instanceof Error ? failure.message : String(failure)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

watch(
  () => props.kind,
  () => {
    results.value = []
    void search()
  },
  { immediate: true },
)
</script>

<template>
  <div class="flex flex-col gap-2" data-testid="request-source-picker">
    <form class="flex gap-2" @submit.prevent="search">
      <label :for="searchId" class="sr-only">{{ t('backlog.source.searchLabel') }}</label>
      <input
        :id="searchId"
        v-model="query"
        data-testid="request-source-search"
        :placeholder="t('backlog.source.searchPlaceholder')"
        :class="SEARCH_CLASSES"
      />
      <UiButton variant="quiet" size="sm" :disabled="loading" @press="search">
        {{ loading ? t('backlog.source.searching') : t('backlog.source.search') }}
      </UiButton>
    </form>
    <p v-if="error" class="text-tiny text-danger" role="alert">{{ error }}</p>
    <ul v-else class="flex max-h-44 flex-col overflow-y-auto rounded-md border border-line p-1">
      <li v-if="!loading && results.length === 0" class="px-2 py-1.5 text-tiny text-muted">
        {{ t('backlog.source.empty') }}
      </li>
      <li v-for="item in results" :key="item.number">
        <button
          type="button"
          :class="RESULT_CLASSES"
          :data-testid="`request-source-item-${item.number}`"
          @click="emit('pick', item)"
        >
          <span :class="NUMBER_CLASSES">#{{ item.number }}</span>
          <span class="min-w-0 flex-1">
            <span class="block truncate">{{ item.title }}</span>
            <span class="flex flex-wrap gap-1">
              <span v-if="item.isDraft" :class="LABEL_CLASSES">{{ t('backlog.source.draft') }}</span>
              <span v-if="item.headBranch" :class="[LABEL_CLASSES, 'font-mono']">{{ item.headBranch }}</span>
              <span v-for="label in item.labels" :key="label" :class="LABEL_CLASSES">{{ label }}</span>
            </span>
          </span>
        </button>
      </li>
    </ul>
  </div>
</template>
