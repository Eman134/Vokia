<script setup lang="ts">
import { FileCode, FileText } from 'lucide-vue-next'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjects } from '../../projects/useProjects'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { searchWorkspaceFiles, type WorkspaceSearchMatch } from '../workspaceTreeApi'

const DEBOUNCE_MS = 180

const props = defineProps<{ query: string }>()

const { t } = useI18n()
const projects = useProjects()
const tree = useWorkspaceTree()

const results = ref<WorkspaceSearchMatch[]>([])
const loading = ref(false)
let timer: ReturnType<typeof setTimeout> | null = null
let requestSeq = 0

const filenameMatches = computed(() => results.value.filter((item) => item.matchKind === 'filename'))
const contentMatches = computed(() => results.value.filter((item) => item.matchKind === 'content'))

async function runSearch(rawQuery: string): Promise<void> {
  const projectId = projects.selected?.id
  const trimmed = rawQuery.trim()
  if (!projectId || trimmed.length < 2) {
    results.value = []
    loading.value = false
    return
  }
  const seq = (requestSeq += 1)
  loading.value = true
  try {
    const found = await searchWorkspaceFiles({
      projectId,
      rootPath: tree.activeRoot || null,
      query: trimmed,
    })
    if (seq !== requestSeq) return
    results.value = found
  } catch {
    if (seq !== requestSeq) return
    results.value = []
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

watch(
  () => [props.query, projects.selected?.id, tree.activeRoot] as const,
  ([query]) => {
    if (timer !== null) clearTimeout(timer)
    if (query.trim().length < 2) {
      results.value = []
      loading.value = false
      return
    }
    loading.value = true
    timer = setTimeout(() => void runSearch(query), DEBOUNCE_MS)
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  if (timer !== null) clearTimeout(timer)
})
</script>

<template>
  <div class="flex flex-col gap-2 px-1.5" data-testid="workspace-search-results">
    <p v-if="loading && results.length === 0" class="px-2 py-3 text-center text-caption text-muted">
      {{ t('workspaceTree.searchLoading') }}
    </p>

    <p v-else-if="results.length === 0" class="px-2 py-4 text-center text-caption text-muted">
      {{ t('workspaceTree.searchEmpty') }}
    </p>

    <template v-else>
      <section v-if="filenameMatches.length > 0" class="flex flex-col gap-0.5">
        <h3 class="px-2 py-0.5 text-tiny font-semibold uppercase tracking-wide text-faint">
          {{ t('workspaceTree.searchFilesHeading', { count: filenameMatches.length }) }}
        </h3>
        <button
          v-for="item in filenameMatches"
          :key="`name:${item.relativePath}`"
          type="button"
          data-tree-nav-item
          :class="[
            'flex w-full cursor-pointer items-center gap-1.5 rounded-sm px-2 py-1 text-left text-caption text-ink transition-colors hover:bg-hover',
            INK_FOCUS_CLASSES,
          ]"
          :title="item.relativePath"
          @click="tree.openFromTree(item.relativePath)"
        >
          <UiIcon :icon="FileCode" :size="13" class="shrink-0 text-muted" />
          <span class="truncate font-medium">{{ item.name }}</span>
          <span class="ml-auto truncate font-mono text-tiny text-faint">{{ item.relativePath }}</span>
        </button>
      </section>

      <section v-if="contentMatches.length > 0" class="flex flex-col gap-0.5">
        <h3 class="px-2 py-0.5 text-tiny font-semibold uppercase tracking-wide text-faint">
          {{ t('workspaceTree.searchContentHeading', { count: contentMatches.length }) }}
        </h3>
        <button
          v-for="item in contentMatches"
          :key="`content:${item.relativePath}:${item.lineNumber}`"
          type="button"
          data-tree-nav-item
          :class="[
            'flex w-full cursor-pointer flex-col gap-0.5 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover',
            INK_FOCUS_CLASSES,
          ]"
          :title="`${item.relativePath}:${item.lineNumber ?? ''}`"
          @click="tree.openFromTree(item.relativePath)"
        >
          <div class="flex min-w-0 items-center gap-1.5 text-caption">
            <UiIcon :icon="FileText" :size="13" class="shrink-0 text-accent" />
            <span class="truncate font-medium text-ink">{{ item.name }}</span>
            <span v-if="item.lineNumber" class="shrink-0 rounded-sm bg-surface-2 px-1 font-mono text-tiny text-muted">
              :{{ item.lineNumber }}
            </span>
          </div>
          <p v-if="item.snippet" class="truncate pl-4.5 font-mono text-tiny text-muted">
            {{ item.snippet }}
          </p>
        </button>
      </section>
    </template>
  </div>
</template>
