<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FolderGit2, GitBranch, Plus, Search } from 'lucide-vue-next'
import { useProjectPages } from '../../../shell/pagesIsland/useProjectPages'
import { branchCheckout, type SelectedGitRef } from './gitRefs'
import { useGitRefOptions } from './useGitRefOptions'
import { useWorktreeCreation } from './useWorktreeCreation'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { useDismiss } from '../../../ui/useDismiss'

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
const baseRef = ref('')
const branchName = ref('')
const rootRef = ref<HTMLElement | null>(null)
const triggerRef = ref<HTMLButtonElement | null>(null)
const inputRef = ref<HTMLInputElement | null>(null)
const branchInputRef = ref<HTMLInputElement | null>(null)
const {
  options,
  refs: refsList,
  refresh,
} = useGitRefOptions({
  projectId: () => props.projectId,
  selection: () => props.modelValue,
  select: (value) => emit('update:modelValue', value),
})

const {
  creating,
  error: createError,
  create,
} = useWorktreeCreation({
  projectId: () => props.projectId,
  select: (value) => emit('update:modelValue', value),
  refresh,
})

watch(
  () => props.projectId,
  () => {
    open.value = false
    creatingMode.value = false
    createError.value = null
    query.value = ''
  },
)

// A branch também muda pelo menu das páginas do projeto.
watch(
  () => (pages.project?.id === props.projectId ? pages.git.branch : null),
  (branch) => {
    if (branch !== null && branch !== options.value?.currentBranch) void refresh()
  },
)

const baseCandidates = computed(() => [...new Set(refsList.value.map((item) => item.base))])

const filteredRefs = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return refsList.value
  return refsList.value.filter(
    (item) => item.label.toLowerCase().includes(q) || item.kind.includes(q),
  )
})

const isWorktreeSelected = computed(() => props.modelValue?.kind === 'worktree')
const activeLabel = computed(() =>
  creating.value ? t('workHub.worktreeCreating') : props.modelValue?.label || options.value?.currentBranch || 'branch',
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
  void refresh()
  await nextTick()
  inputRef.value?.focus()
}

// Branch sem worktree não tem pasta onde o agente rodar: escolhê-la cria o worktree dela.
async function select(item: SelectedGitRef): Promise<void> {
  const target = branchCheckout(item, refsList.value)
  if ('ref' in target) {
    emit('update:modelValue', target.ref)
  } else if (!(await create({ branch: target.branch, useExistingBranch: true }))) {
    return
  }
  close(true)
}

async function openCreateForm(): Promise<void> {
  creatingMode.value = true
  createError.value = null
  branchName.value = ''
  baseRef.value = props.modelValue?.base || baseCandidates.value[0] || ''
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
  if (await create({ baseRef: baseRef.value || null, branch: branchName.value || null })) close(true)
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
              :title="item.path ?? undefined"
              :class="[
                'flex w-full cursor-pointer items-center justify-between gap-2 disabled:cursor-wait disabled:opacity-60 rounded-sm px-2 py-1.5 text-left text-caption transition-colors',
                isSelected(item)
                  ? SELECTED_ROW_CLASSES
                  : 'text-ink hover:bg-hover',
                INK_FOCUS_CLASSES,
              ]"
              :disabled="creating"
              @click="void select(item)"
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
        <p v-if="createError" role="alert" class="border-t border-line px-2.5 py-1.5 text-tiny text-danger">{{ createError }}</p>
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
