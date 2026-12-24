<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { GitBranch, Search } from 'lucide-vue-next'
import { useProjectPages } from '../../../shell/pagesIsland/useProjectPages'
import { fetchCardWorkspaceOptions, type CardWorkspaceOptions } from '../../backlog/cardWorkspaceApi'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'

export interface SelectedGitRef {
  label: string
  path: string | null
  kind: 'current' | 'worktree' | 'branch' | 'remote'
}

const props = defineProps<{
  projectId: number | null
  modelValue: SelectedGitRef | null
}>()

const emit = defineEmits<{
  'update:modelValue': [value: SelectedGitRef | null]
}>()

const { t } = useI18n()
const pages = useProjectPages()
const open = ref(false)
const query = ref('')
const rootRef = ref<HTMLElement | null>(null)
const inputRef = ref<HTMLInputElement | null>(null)
const options = ref<CardWorkspaceOptions | null>(null)

async function loadOptions(projectId: number | null): Promise<void> {
  if (projectId === null) {
    options.value = null
    emit('update:modelValue', null)
    return
  }
  try {
    const loaded = await fetchCardWorkspaceOptions(projectId)
    if (props.projectId !== projectId) return
    options.value = loaded
    if (!loaded.isGitRepo) {
      emit('update:modelValue', null)
      return
    }
    if (loaded.currentBranch) {
      emit('update:modelValue', {
        label: loaded.currentBranch,
        path: null,
        kind: 'current',
      })
    } else {
      emit('update:modelValue', null)
    }
  } catch {
    if (props.projectId === projectId) {
      options.value = null
      emit('update:modelValue', null)
    }
  }
}

watch(
  () => props.projectId,
  (id) => {
    open.value = false
    query.value = ''
    void loadOptions(id)
  },
  { immediate: true },
)

// A branch também muda pelo menu das páginas do projeto; a escolha manual do usuário é mantida.
watch(
  () => (pages.project?.id === props.projectId ? pages.git.branch : null),
  (branch) => {
    if (branch !== null && props.modelValue?.kind === 'current' && props.modelValue.label !== branch) void loadOptions(props.projectId)
  },
)

const refsList = computed<SelectedGitRef[]>(() => {
  const opts = options.value
  if (!opts?.isGitRepo) return []
  const items: SelectedGitRef[] = []
  const seen = new Set<string>()

  if (opts.currentBranch) {
    items.push({ label: opts.currentBranch, path: null, kind: 'current' })
    seen.add(`current:${opts.currentBranch}`)
    seen.add(`branch:${opts.currentBranch}`)
  }

  for (const wt of opts.worktrees) {
    if (wt.isMain) continue
    const label = wt.branch || wt.itemId || wt.head.slice(0, 7)
    const key = `worktree:${label}:${wt.path}`
    if (seen.has(key)) continue
    seen.add(key)
    items.push({ label, path: wt.path, kind: 'worktree' })
  }

  for (const branch of opts.branches) {
    if (branch.current) continue
    const kind = branch.remote ? 'remote' : 'branch'
    const key = `${kind}:${branch.name}`
    if (seen.has(key)) continue
    seen.add(key)
    items.push({ label: branch.name, path: null, kind })
  }

  return items
})

const filteredRefs = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return refsList.value
  return refsList.value.filter(
    (item) => item.label.toLowerCase().includes(q) || item.kind.includes(q),
  )
})

const refTitle = computed(() => `${t('workHub.selectRefTitle')}: ${activeLabel.value}`)
const activeLabel = computed(
  () => props.modelValue?.label || options.value?.currentBranch || 'branch',
)

function isSelected(item: SelectedGitRef): boolean {
  if (!props.modelValue) return item.kind === 'current'
  return (
    props.modelValue.label === item.label &&
    props.modelValue.kind === item.kind &&
    props.modelValue.path === item.path
  )
}

async function toggle(): Promise<void> {
  open.value = !open.value
  if (open.value) {
    query.value = ''
    await nextTick()
    inputRef.value?.focus()
  }
}

function select(item: SelectedGitRef): void {
  emit('update:modelValue', item)
  open.value = false
}

function onPointerDown(event: PointerEvent): void {
  if (open.value && event.target instanceof Node && !rootRef.value?.contains(event.target)) {
    open.value = false
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (open.value && event.key === 'Escape') {
    open.value = false
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
  window.addEventListener('keydown', onKeydown)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
  window.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <div v-if="options?.isGitRepo && refsList.length > 0" ref="rootRef" class="relative inline-flex items-center">
    <button
      type="button"
      class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
      :class="INK_FOCUS_CLASSES"
      :title="refTitle"
      :aria-label="refTitle"
      aria-haspopup="listbox"
      :aria-expanded="open"
      @click="toggle"
    >
      <GitBranch class="size-3.5 shrink-0" />
      <span :class="['max-w-36 truncate font-mono', COMPOSER_LABEL_CLASSES]">{{ activeLabel }}</span>
    </button>

    <div
      v-if="open"
      class="absolute right-0 bottom-full z-50 mb-1.5 flex w-72 max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
    >
      <div class="flex items-center gap-2 border-b border-line px-2.5 py-2">
        <Search class="size-3.5 shrink-0 text-muted" />
        <input
          ref="inputRef"
          v-model="query"
          type="text"
          :placeholder="t('workHub.searchRefs')"
          class="min-w-0 flex-1 border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
        />
      </div>
      <ul role="listbox" class="flex max-h-56 flex-col gap-0.5 overflow-y-auto p-1">
        <li v-for="item in filteredRefs" :key="`${item.kind}:${item.label}:${item.path ?? ''}`" role="presentation">
          <button
            type="button"
            role="option"
            :aria-selected="isSelected(item)"
            :class="[
              'flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left text-caption transition-colors',
              isSelected(item)
                ? SELECTED_ROW_CLASSES
                : 'text-ink hover:bg-hover',
              INK_FOCUS_CLASSES,
            ]"
            @click="select(item)"
          >
            <span class="min-w-0 flex-1 truncate font-mono">{{ item.label }}</span>
            <span class="shrink-0 text-tiny text-faint">{{ item.kind }}</span>
            <UiSelectionMark v-if="isSelected(item)" />
          </button>
        </li>
        <li v-if="filteredRefs.length === 0" class="px-2 py-3 text-center text-tiny text-faint">
          {{ t('workHub.noRefsFound') }}
        </li>
      </ul>
    </div>
  </div>
</template>
