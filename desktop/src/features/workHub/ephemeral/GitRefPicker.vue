<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FolderGit2, GitBranch, Plus, Search } from 'lucide-vue-next'
import { useProjectPages } from '../../../shell/pagesIsland/useProjectPages'
import {
  createProjectWorktree,
  fetchCardWorkspaceOptions,
  type CardWorkspaceOptions,
} from '../../backlog/cardWorkspaceApi'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { useDismiss } from '../../../ui/useDismiss'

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
const creatingMode = ref(false)
const creating = ref(false)
const createError = ref<string | null>(null)
const baseRef = ref('')
const branchName = ref('')
const rootRef = ref<HTMLElement | null>(null)
const triggerRef = ref<HTMLButtonElement | null>(null)
const inputRef = ref<HTMLInputElement | null>(null)
const branchInputRef = ref<HTMLInputElement | null>(null)
const options = ref<CardWorkspaceOptions | null>(null)

async function loadOptions(projectId: number | null, preserveSelection = true): Promise<void> {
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
    if (preserveSelection && props.modelValue) {
      const current = props.modelValue
      const worktreeValid =
        current.kind === 'worktree' &&
        Boolean(current.path) &&
        loaded.worktrees.some((wt) => wt.path === current.path)
      const branchValid =
        (current.kind === 'branch' || current.kind === 'remote') &&
        loaded.branches.some((br) => br.name === current.label && (br.remote ? 'remote' : 'branch') === current.kind)
      if (worktreeValid || branchValid) return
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
    creatingMode.value = false
    createError.value = null
    query.value = ''
    void loadOptions(id)
  },
  { immediate: true },
)

// A branch também muda pelo menu das páginas do projeto; a escolha manual do usuário é mantida.
watch(
  () => (pages.project?.id === props.projectId ? pages.git.branch : null),
  (branch) => {
    if (branch !== null && props.modelValue?.kind === 'current' && props.modelValue.label !== branch) {
      void loadOptions(props.projectId, true)
    }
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

const baseCandidates = computed(() => {
  const seen = new Set<string>()
  const list: string[] = []
  for (const item of refsList.value) {
    if (!item.label || seen.has(item.label)) continue
    seen.add(item.label)
    list.push(item.label)
  }
  return list
})

const filteredRefs = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return refsList.value
  return refsList.value.filter(
    (item) => item.label.toLowerCase().includes(q) || item.kind.includes(q),
  )
})

const isWorktreeSelected = computed(() => props.modelValue?.kind === 'worktree')
const activeLabel = computed(
  () => props.modelValue?.label || options.value?.currentBranch || 'branch',
)
const refTitle = computed(() => `${t('workHub.selectRefTitle')}: ${activeLabel.value}`)

function isSelected(item: SelectedGitRef): boolean {
  if (!props.modelValue) return item.kind === 'current'
  return (
    props.modelValue.label === item.label &&
    props.modelValue.kind === item.kind &&
    props.modelValue.path === item.path
  )
}

function close(restoreFocus = false): void {
  open.value = false
  creatingMode.value = false
  createError.value = null
  if (restoreFocus) triggerRef.value?.focus()
}

async function toggle(): Promise<void> {
  if (open.value) {
    close()
    return
  }
  open.value = true
  creatingMode.value = false
  createError.value = null
  query.value = ''
  await nextTick()
  inputRef.value?.focus()
}

function select(item: SelectedGitRef): void {
  emit('update:modelValue', item)
  close(true)
}

async function openCreateForm(): Promise<void> {
  creatingMode.value = true
  createError.value = null
  branchName.value = ''
  baseRef.value =
    props.modelValue?.label ||
    options.value?.currentBranch ||
    baseCandidates.value[0] ||
    ''
  await nextTick()
  branchInputRef.value?.focus()
}

async function cancelCreate(): Promise<void> {
  creatingMode.value = false
  createError.value = null
  await nextTick()
  inputRef.value?.focus()
}

async function submitCreateWorktree(): Promise<void> {
  if (props.projectId === null || creating.value) return
  creating.value = true
  createError.value = null
  try {
    const created = await createProjectWorktree(props.projectId, {
      baseRef: baseRef.value || null,
      branch: branchName.value || null,
    })
    const nextRef: SelectedGitRef = {
      label: created.branch,
      path: created.path,
      kind: 'worktree',
    }
    emit('update:modelValue', nextRef)
    await loadOptions(props.projectId, true)
    close(true)
  } catch (error) {
    createError.value = String(error)
  } finally {
    creating.value = false
  }
}

useDismiss({
  active: () => open.value,
  roots: () => [rootRef.value],
  onOutside: () => close(false),
  onEscape: () => close(true),
})
</script>

<template>
  <div v-if="options?.isGitRepo && refsList.length > 0" ref="rootRef" class="relative inline-flex items-center">
    <button
      ref="triggerRef"
      type="button"
      :class="[
        'inline-flex cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-tiny transition-colors hover:bg-hover hover:text-ink',
        isWorktreeSelected ? 'bg-accent-soft/60 text-ink' : 'text-muted',
        INK_FOCUS_CLASSES,
      ]"
      :title="refTitle"
      :aria-label="refTitle"
      aria-haspopup="listbox"
      :aria-expanded="open"
      @click="toggle"
    >
      <FolderGit2 v-if="isWorktreeSelected" class="size-3.5 shrink-0 text-accent" />
      <GitBranch v-else class="size-3.5 shrink-0" />
      <span :class="['max-w-36 truncate font-mono', COMPOSER_LABEL_CLASSES]">{{ activeLabel }}</span>
    </button>

    <div
      v-if="open"
      class="absolute right-0 bottom-full z-50 mb-1.5 flex w-72 max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
    >
      <template v-if="creatingMode">
        <form class="flex flex-col gap-2.5 p-2.5" @submit.prevent="void submitCreateWorktree()">
          <div class="flex items-center gap-1.5 text-caption font-medium text-ink">
            <FolderGit2 class="size-3.5 shrink-0 text-accent" />
            <span>{{ t('workHub.createWorktreeTitle') }}</span>
          </div>

          <label class="flex flex-col gap-1">
            <span class="text-tiny text-muted">{{ t('workHub.worktreeBaseLabel') }}</span>
            <select
              v-model="baseRef"
              :disabled="creating"
              class="w-full cursor-pointer rounded-sm border border-line bg-bg px-2 py-1 font-mono text-caption text-ink outline-none focus:border-ink disabled:cursor-not-allowed disabled:opacity-60"
            >
              <option v-for="candidate in baseCandidates" :key="candidate" :value="candidate">
                {{ candidate }}
              </option>
            </select>
          </label>

          <label class="flex flex-col gap-1">
            <span class="text-tiny text-muted">{{ t('workHub.worktreeBranchLabel') }}</span>
            <input
              ref="branchInputRef"
              v-model="branchName"
              type="text"
              :disabled="creating"
              :placeholder="t('workHub.worktreeBranchPlaceholder')"
              class="w-full rounded-sm border border-line bg-bg px-2 py-1 font-mono text-caption text-ink outline-none placeholder:text-faint focus:border-ink disabled:cursor-not-allowed disabled:opacity-60"
            />
          </label>

          <p v-if="createError" class="text-tiny text-danger">{{ createError }}</p>

          <div class="flex items-center justify-end gap-1.5 pt-0.5">
            <button
              type="button"
              :disabled="creating"
              class="cursor-pointer rounded-sm px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-50"
              @click="void cancelCreate()"
            >
              {{ t('workHub.worktreeCancel') }}
            </button>
            <button
              type="submit"
              :disabled="creating"
              class="cursor-pointer rounded-sm bg-ink px-2.5 py-1 text-tiny font-medium text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50"
            >
              {{ creating ? t('workHub.worktreeCreating') : t('workHub.worktreeCreateAction') }}
            </button>
          </div>
        </form>
      </template>

      <template v-else>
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
              <span class="flex min-w-0 flex-1 items-center gap-1.5">
                <FolderGit2 v-if="item.kind === 'worktree'" class="size-3.5 shrink-0 text-accent" />
                <span class="min-w-0 flex-1 truncate font-mono">{{ item.label }}</span>
              </span>
              <span class="shrink-0 text-tiny text-faint">{{ item.kind }}</span>
              <UiSelectionMark v-if="isSelected(item)" />
            </button>
          </li>
          <li v-if="filteredRefs.length === 0" class="px-2 py-3 text-center text-tiny text-faint">
            {{ t('workHub.noRefsFound') }}
          </li>
        </ul>
        <div v-if="options?.canBranch" class="border-t border-line p-1">
          <button
            type="button"
            :class="[
              'flex w-full cursor-pointer items-center gap-1.5 rounded-sm px-2 py-1.5 text-left text-caption text-ink transition-colors hover:bg-hover',
              INK_FOCUS_CLASSES,
            ]"
            @click="void openCreateForm()"
          >
            <Plus class="size-3.5 shrink-0 text-accent" />
            <span>{{ t('workHub.newWorktree') }}</span>
          </button>
        </div>
      </template>
    </div>
  </div>
</template>
