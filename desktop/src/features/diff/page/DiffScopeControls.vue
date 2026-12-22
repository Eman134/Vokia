<script setup lang="ts">
import { ArrowDown, ArrowUp, ChevronDown, CloudDownload, GitBranch, GitCompareArrows, RefreshCw } from 'lucide-vue-next'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import type { CardWorkspaceOptions } from '../../backlog/cardWorkspaceApi'
import GitSyncStatus from './GitSyncStatus.vue'
import type { DiffPageState } from './useDiffPage'

const BRANCH_SELECT_CLASSES = 'bg-transparent font-mono text-caption text-ink outline-none cursor-pointer'
const POPOVER_SELECT_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface px-2 font-mono text-small text-ink ${INK_FOCUS_CLASSES}`

const props = defineProps<{ page: DiffPageState }>()
const { t } = useI18n()
const { scope, changes, git } = props.page

const scopeOpen = ref(false)
const scopeRoot = ref<HTMLElement>()

const hasScopeOptions = computed(
  () => Boolean(scope.options.value && (scope.options.value.worktrees.length > 0 || scope.options.value.branches.length > 0)),
)
const hasCustomScope = computed(
  () => scope.rootPath.value !== null || scope.baseRef.value !== '' || scope.targetRef.value !== '',
)
const scopeSummary = computed(() => {
  const base = scope.baseRef.value || 'HEAD'
  const target = scope.targetRef.value || t('diffPage.workingTreeTarget')
  return `${base} → ${target}`
})

function worktreeLabel(wt: CardWorkspaceOptions['worktrees'][number]): string {
  const item = wt.itemId ? ` · #${wt.itemId}` : ''
  const dirty = wt.dirty ? ` (${t('diffPage.worktreeDirty')})` : ''
  return `${wt.branch || wt.path}${item}${dirty}`
}

function onPointerDown(event: PointerEvent): void {
  if (!scopeOpen.value) return
  if (scopeRoot.value && event.target instanceof Node && scopeRoot.value.contains(event.target)) return
  scopeOpen.value = false
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && scopeOpen.value) scopeOpen.value = false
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
  <div class="flex min-w-0 flex-wrap items-center gap-1.5">
    <span
      v-if="changes.isGitRepo.value && changes.branch.value"
      class="inline-flex h-8 items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 font-mono text-caption text-muted"
    >
      <UiIcon :icon="GitBranch" :size="13" class="shrink-0 text-accent" />
      <select
        v-if="scope.options.value && scope.options.value.branches.length > 0"
        :value="changes.branch.value"
        data-testid="diff-checkout-branch"
        :class="['max-w-36', BRANCH_SELECT_CLASSES]"
        @change="git.switchBranch(($event.target as HTMLSelectElement).value)"
      >
        <option v-for="b in scope.localBranches.value" :key="b.name" :value="b.name">{{ b.name }}</option>
      </select>
      <span v-else class="text-ink">{{ changes.branch.value }}</span>
    </span>

    <div v-if="changes.isGitRepo.value && hasScopeOptions" ref="scopeRoot" class="relative">
      <button
        type="button"
        class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-caption transition-colors"
        :class="[
          INK_FOCUS_CLASSES,
          hasCustomScope || scopeOpen
            ? 'border-graphite-soft bg-surface-2 text-ink'
            : 'border-line bg-surface text-muted hover:bg-surface-2 hover:text-ink',
        ]"
        :aria-expanded="scopeOpen"
        data-testid="diff-scope-trigger"
        @click="scopeOpen = !scopeOpen"
      >
        <UiIcon :icon="GitCompareArrows" :size="13" class="shrink-0" />
        <span class="max-w-56 truncate font-mono text-small">{{ scopeSummary }}</span>
        <span v-if="hasCustomScope" class="size-1.5 shrink-0 rounded-full bg-accent" aria-hidden="true" />
        <UiIcon :icon="ChevronDown" :size="12" class="shrink-0 opacity-70" />
      </button>

      <div
        v-if="scopeOpen && scope.options.value"
        class="absolute left-0 top-full z-30 mt-1.5 flex w-72 max-w-[calc(100vw-2rem)] flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-paper"
      >
        <label v-if="scope.options.value.worktrees.length > 0" class="flex flex-col gap-1">
          <span class="text-tiny font-medium text-muted">{{ t('diffPage.workspaceLabel') }}</span>
          <select v-model="scope.rootPath.value" data-testid="diff-worktree-select" :class="POPOVER_SELECT_CLASSES">
            <option :value="null">
              {{ scope.options.value.currentBranch ? t('diffPage.mainWorkspace', { branch: scope.options.value.currentBranch }) : t('diffPage.mainWorkspaceNoBranch') }}
            </option>
            <option v-for="wt in scope.extraWorktrees.value" :key="wt.path" :value="wt.path">{{ worktreeLabel(wt) }}</option>
          </select>
        </label>
        <template v-if="scope.options.value.branches.length > 0">
          <label class="flex flex-col gap-1">
            <span class="text-tiny font-medium text-muted">{{ t('diffPage.baseRefLabel') }}</span>
            <select v-model="scope.baseRef.value" data-testid="diff-base-select" :class="POPOVER_SELECT_CLASSES">
              <option value="">{{ t('diffPage.workingTreeBase') }}</option>
              <option v-for="b in scope.options.value.branches" :key="b.name" :value="b.name">{{ b.name }}</option>
            </select>
          </label>
          <label class="flex flex-col gap-1">
            <span class="text-tiny font-medium text-muted">{{ t('diffPage.targetRefLabel') }}</span>
            <select v-model="scope.targetRef.value" data-testid="diff-target-select" :class="POPOVER_SELECT_CLASSES">
              <option value="">{{ t('diffPage.workingTreeTarget') }}</option>
              <option v-for="b in scope.options.value.branches" :key="b.name" :value="b.name">{{ b.name }}</option>
            </select>
          </label>
        </template>
      </div>
    </div>
  </div>

  <div class="flex shrink-0 flex-wrap items-center gap-1">
    <GitSyncStatus v-if="changes.isGitRepo.value && git.summary.value?.remote" :page="page" />

    <template v-if="changes.isGitRepo.value && git.summary.value?.remote">
      <UiTooltip :text="t('diffPage.fetchOrigin')">
        <UiButton variant="quiet" size="sm" class="px-2" :aria-label="t('diffPage.fetchOrigin')" :disabled="git.syncing.value" @press="git.sync('fetch')">
          <UiIcon :icon="git.syncing.value && git.syncAction.value === 'fetch' ? RefreshCw : CloudDownload" :size="14" :class="git.syncing.value && git.syncAction.value === 'fetch' && 'animate-spin'" />
        </UiButton>
      </UiTooltip>

      <UiTooltip v-if="git.summary.value.behind > 0" :text="`${t('diffPage.pullOrigin')} (${git.summary.value.behind})`">
        <UiButton variant="quiet" size="sm" class="px-2" :aria-label="t('diffPage.pullOrigin')" :disabled="git.syncing.value" @press="git.sync('pull')">
          <UiIcon :icon="git.syncing.value && git.syncAction.value === 'pull' ? RefreshCw : ArrowDown" :size="14" :class="git.syncing.value && git.syncAction.value === 'pull' && 'animate-spin'" />
          <span class="rounded-full bg-surface-2 px-1.5 text-tiny font-medium text-ink tabular-nums">{{ git.summary.value.behind }}</span>
        </UiButton>
      </UiTooltip>

      <UiTooltip :text="t('diffPage.pushOrigin')">
        <UiButton variant="quiet" size="sm" class="px-2" :aria-label="t('diffPage.pushOrigin')" :disabled="git.syncing.value" @press="git.sync('push')">
          <UiIcon :icon="git.syncing.value && git.syncAction.value === 'push' ? RefreshCw : ArrowUp" :size="14" :class="git.syncing.value && git.syncAction.value === 'push' && 'animate-spin'" />
          <span v-if="git.summary.value.ahead > 0" class="rounded-full bg-accent-soft px-1.5 text-tiny font-medium text-accent tabular-nums">{{ git.summary.value.ahead }}</span>
        </UiButton>
      </UiTooltip>

      <span class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
    </template>

    <UiTooltip :text="t('diffPage.refresh')">
      <UiButton variant="quiet" size="sm" class="px-2" :aria-label="t('diffPage.refresh')" :disabled="changes.loading.value" @press="page.refreshAll">
        <UiIcon :icon="RefreshCw" :size="14" :class="changes.loading.value && 'animate-spin'" />
      </UiButton>
    </UiTooltip>
  </div>
</template>
