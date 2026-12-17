<script setup lang="ts">
import { ArrowDown, ArrowUp, GitBranch, RefreshCw } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import type { CardWorkspaceOptions } from '../../backlog/cardWorkspaceApi'
import { PICKER_LABEL_CLASSES } from './diffStyle'
import type { DiffPageState } from './useDiffPage'

const SELECT_CLASSES = 'bg-transparent font-mono text-small text-ink outline-none'

const props = defineProps<{ page: DiffPageState }>()
const { t } = useI18n()
const { scope, changes, git } = props.page

function worktreeLabel(wt: CardWorkspaceOptions['worktrees'][number]): string {
  const item = wt.itemId ? ` · #${wt.itemId}` : ''
  const dirty = wt.dirty ? ` (${t('diffPage.worktreeDirty')})` : ''
  return `${wt.branch || wt.path}${item}${dirty}`
}
</script>

<template>
  <div v-if="changes.isGitRepo.value && scope.options.value" class="flex flex-wrap items-center gap-2">
    <label v-if="scope.options.value.worktrees.length > 0" :class="PICKER_LABEL_CLASSES">
      <span class="text-tiny text-faint">{{ t('diffPage.workspaceLabel') }}</span>
      <select v-model="scope.rootPath.value" data-testid="diff-worktree-select" :class="['max-w-48', SELECT_CLASSES]">
        <option :value="null">
          {{ scope.options.value.currentBranch ? t('diffPage.mainWorkspace', { branch: scope.options.value.currentBranch }) : t('diffPage.mainWorkspaceNoBranch') }}
        </option>
        <option v-for="wt in scope.extraWorktrees.value" :key="wt.path" :value="wt.path">{{ worktreeLabel(wt) }}</option>
      </select>
    </label>
    <template v-if="scope.options.value.branches.length > 0">
      <label :class="PICKER_LABEL_CLASSES">
        <span class="text-tiny text-faint">{{ t('diffPage.baseRefLabel') }}</span>
        <select v-model="scope.baseRef.value" data-testid="diff-base-select" :class="['max-w-44', SELECT_CLASSES]">
          <option value="">{{ t('diffPage.workingTreeBase') }}</option>
          <option v-for="b in scope.options.value.branches" :key="b.name" :value="b.name">{{ b.name }}</option>
        </select>
      </label>
      <label :class="PICKER_LABEL_CLASSES">
        <span class="text-tiny text-faint">{{ t('diffPage.targetRefLabel') }}</span>
        <select v-model="scope.targetRef.value" data-testid="diff-target-select" :class="['max-w-44', SELECT_CLASSES]">
          <option value="">{{ t('diffPage.workingTreeTarget') }}</option>
          <option v-for="b in scope.options.value.branches" :key="b.name" :value="b.name">{{ b.name }}</option>
        </select>
      </label>
    </template>
  </div>

  <span v-if="changes.isGitRepo.value && changes.branch.value" class="inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2.5 py-1 font-mono text-small text-muted">
    <UiIcon :icon="GitBranch" :size="14" />
    <select
      v-if="scope.options.value && scope.options.value.branches.length > 0"
      :value="changes.branch.value"
      data-testid="diff-checkout-branch"
      :class="['max-w-40', SELECT_CLASSES]"
      @change="git.switchBranch(($event.target as HTMLSelectElement).value)"
    >
      <option v-for="b in scope.localBranches.value" :key="b.name" :value="b.name">{{ b.name }}</option>
    </select>
    <span v-else>{{ changes.branch.value }}</span>
  </span>

  <div v-if="changes.isGitRepo.value && git.summary.value?.remote" class="inline-flex items-center gap-1">
    <UiButton variant="quiet" size="sm" :disabled="git.syncing.value" @press="git.sync('fetch')">
      <UiIcon v-if="git.syncing.value && git.syncAction.value === 'fetch'" :icon="RefreshCw" :size="13" class="animate-spin" />
      {{ t('diffPage.fetchOrigin') }}
    </UiButton>
    <UiButton v-if="git.summary.value.behind > 0" variant="quiet" size="sm" :disabled="git.syncing.value" @press="git.sync('pull')">
      <UiIcon :icon="git.syncing.value && git.syncAction.value === 'pull' ? RefreshCw : ArrowDown" :size="13" :class="git.syncing.value && git.syncAction.value === 'pull' && 'animate-spin'" />
      {{ t('diffPage.pullOrigin') }} {{ git.summary.value.behind }}
    </UiButton>
    <UiButton variant="quiet" size="sm" :disabled="git.syncing.value" @press="git.sync('push')">
      <UiIcon :icon="git.syncing.value && git.syncAction.value === 'push' ? RefreshCw : ArrowUp" :size="13" :class="git.syncing.value && git.syncAction.value === 'push' && 'animate-spin'" />
      {{ t('diffPage.pushOrigin') }}
      <span v-if="git.summary.value.ahead > 0" class="rounded-full bg-accent-soft px-1.5 text-tiny text-accent tabular-nums">{{ git.summary.value.ahead }}</span>
    </UiButton>
    <span v-if="git.syncNotice.value" class="px-1 text-tiny font-medium text-ok" data-testid="diff-sync-notice">✓</span>
  </div>

  <UiButton variant="quiet" size="sm" :disabled="changes.loading.value" @press="page.refreshAll">
    <UiIcon :icon="RefreshCw" :size="14" :class="changes.loading.value && 'animate-spin'" />
    {{ t('diffPage.refresh') }}
  </UiButton>
</template>
