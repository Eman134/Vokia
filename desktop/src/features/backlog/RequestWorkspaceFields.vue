<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiCombobox from '../../ui/UiCombobox.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { WorkspaceMode } from './backlogTypes'
import type { CardWorkspaceOptions, GithubItem } from './cardWorkspaceApi'
import { copyableWorktrees, type BranchChoice, type WorkspaceForm, type WorkspaceStart } from './cardWorkspaceForm'

const props = defineProps<{
  options: CardWorkspaceOptions
  pullRequest: GithubItem | null
  error: 'missingBase' | 'missingSource' | null
}>()
const form = defineModel<WorkspaceForm>({ required: true })

const LABEL_CLASSES = 'text-label font-medium text-muted'
const HINT_CLASSES = 'text-tiny leading-snug text-muted'
const BRANCH_INPUT_CLASSES = `h-9 w-full min-w-0 rounded-md border border-line bg-surface px-3 font-mono text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const branchId = useId()
const baseId = useId()

const modeOptions = computed(() => [
  { value: 'auto' as WorkspaceMode, label: t('backlog.workspace.modeAuto') },
  { value: 'worktree' as WorkspaceMode, label: t('backlog.workspace.modeWorktree') },
  { value: 'local' as WorkspaceMode, label: t('backlog.workspace.modeLocal') },
])
const startOptions = computed(() => [
  { value: 'ref' as WorkspaceStart, label: t('backlog.workspace.startRef') },
  { value: 'worktree' as WorkspaceStart, label: t('backlog.workspace.startWorktree') },
])
const branchOptions = computed(() => [
  { value: 'new' as BranchChoice, label: t('backlog.workspace.branchNew') },
  { value: 'existing' as BranchChoice, label: t('backlog.workspace.branchExisting') },
])
const MODE_HINT_KEY: Record<WorkspaceMode, string> = {
  auto: 'backlog.workspace.hintAuto',
  worktree: 'backlog.workspace.hintWorktree',
  local: 'backlog.workspace.hintLocal',
}

const branchNames = computed(() => props.options.branches.map((branch) => branch.name))
const sourceOptions = computed(() =>
  copyableWorktrees(props.options).map((entry) => {
    const owner = entry.isMain
      ? t('backlog.workspace.sourceMain')
      : t('backlog.workspace.sourceCard', { id: entry.itemId })
    const branch = entry.branch ?? entry.head.slice(0, 7)
    const dirty = entry.dirty ? ` · ${t('backlog.workspace.dirty')}` : ''
    return { value: entry.path, label: `${owner} — ${branch}${dirty}` }
  }),
)
const worktreeAllowed = computed(() => props.options.canBranch)
const showBranchName = computed(() => form.value.start === 'worktree' || form.value.branchChoice === 'new' || props.pullRequest)
</script>

<template>
  <fieldset class="flex flex-col gap-2.5 rounded-md border border-line p-3" data-testid="request-workspace">
    <legend class="px-1 text-label font-semibold text-ink">{{ t('backlog.workspace.heading') }}</legend>

    <p v-if="!worktreeAllowed" :class="HINT_CLASSES">{{ t('backlog.workspace.noCommits') }}</p>
    <div class="flex flex-col gap-1">
      <span :class="LABEL_CLASSES">{{ t('backlog.workspace.modeLabel') }}</span>
      <UiSegmented
        v-model="form.mode"
        :options="worktreeAllowed ? modeOptions : modeOptions.filter((option) => option.value !== 'worktree')"
        :label="t('backlog.workspace.modeLabel')"
        wrap
      />
      <p :class="HINT_CLASSES">{{ t(MODE_HINT_KEY[form.mode]) }}</p>
    </div>

    <template v-if="form.mode === 'worktree'">
      <p v-if="pullRequest" :class="HINT_CLASSES" data-testid="request-workspace-pr">
        {{ t('backlog.workspace.prInfo', { number: pullRequest.number, branch: pullRequest.headBranch ?? '' }) }}
      </p>
      <template v-else>
        <div class="flex flex-col gap-1">
          <span :class="LABEL_CLASSES">{{ t('backlog.workspace.startLabel') }}</span>
          <UiSegmented v-model="form.start" :options="startOptions" :label="t('backlog.workspace.startLabel')" wrap />
        </div>

        <template v-if="form.start === 'ref'">
          <label class="flex flex-col gap-1" :for="baseId">
            <span :class="LABEL_CLASSES">{{ t('backlog.workspace.baseLabel') }}</span>
            <UiCombobox
              :id="baseId"
              v-model="form.baseRef"
              :options="branchNames"
              :placeholder="t('backlog.workspace.basePlaceholder')"
            />
          </label>
          <UiSegmented v-model="form.branchChoice" :options="branchOptions" :label="t('backlog.workspace.branchLabel')" wrap />
        </template>

        <template v-else>
          <div class="flex flex-col gap-1">
            <span :class="LABEL_CLASSES">{{ t('backlog.workspace.sourceLabel') }}</span>
            <UiSelect v-model="form.copyFromPath" :options="sourceOptions" :label="t('backlog.workspace.sourceLabel')" />
          </div>
          <label class="flex cursor-pointer items-center gap-2 text-small text-ink">
            <input
              v-model="form.includeChanges"
              type="checkbox"
              data-testid="request-workspace-include-changes"
              class="size-3.5 cursor-pointer accent-accent"
            />
            <span>{{ t('backlog.workspace.includeChanges') }}</span>
          </label>
        </template>
      </template>

      <label v-if="showBranchName" class="flex flex-col gap-1" :for="branchId">
        <span :class="LABEL_CLASSES">{{ t('backlog.workspace.branchLabel') }}</span>
        <input
          :id="branchId"
          v-model="form.branch"
          data-testid="request-workspace-branch"
          spellcheck="false"
          :placeholder="t('backlog.workspace.branchPlaceholder')"
          :class="BRANCH_INPUT_CLASSES"
        />
      </label>

      <p v-if="options.worktreeInclude.length > 0" :class="HINT_CLASSES">
        {{ t('backlog.workspace.includeInfo', { files: options.worktreeInclude.join(', ') }) }}
      </p>
      <p v-if="error" class="text-tiny text-danger" role="alert">{{ t(`backlog.workspace.${error}`) }}</p>
    </template>
  </fieldset>
</template>
