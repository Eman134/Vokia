<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FileDiff, GitMerge, Layers, Trash2, Zap } from 'lucide-vue-next'
import { useQuickRun } from './useQuickRun'
import { useProjects } from '../projects/useProjects'
import { useRoster } from '../team/useRoster'
import { useFeed } from '../team/useFeed'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiCheckbox from '../../ui/UiCheckbox.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiModal from '../../ui/UiModal.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiTextarea from '../../ui/UiTextarea.vue'

const { t } = useI18n()
const quickRun = useQuickRun()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const navigation = useNavigation()

const selectedProjectId = ref<string>('')
const selectedAgent = ref<string>('')
const prompt = ref('')
const isolateWorktree = ref(true)

const projectOptions = computed(() =>
  projects.projects.map((proj) => ({ label: proj.name, value: String(proj.id) })),
)
const agentOptions = computed(() =>
  roster.agents.map((agent) => ({ label: agent.name, value: agent.id })),
)
const activeRuns = computed(() => quickRun.runs.filter((run) => run.status === 'running'))

watch(
  () => quickRun.isOpen,
  (open) => {
    if (!open) return
    const initialId = projects.selected?.id ?? projects.projects[0]?.id ?? null
    selectedProjectId.value = initialId !== null ? String(initialId) : ''
    selectedAgent.value = roster.agents[0]?.id ?? ''
    prompt.value = quickRun.initialPrompt
    isolateWorktree.value = true
  },
)

async function submit(): Promise<void> {
  const projectId = Number(selectedProjectId.value)
  if (!projectId || !prompt.value.trim() || quickRun.busy) return
  await quickRun.launch({
    projectId,
    prompt: prompt.value.trim(),
    agent: selectedAgent.value || null,
    isolateWorktree: isolateWorktree.value,
  })
}

function openRunThread(quickId: string): void {
  quickRun.close()
  feed.showScreen({ kind: 'thread', itemId: quickId })
  navigation.openConversation()
}
</script>

<template>
  <UiModal
    :open="quickRun.isOpen"
    size="lg"
    z-index="confirm"
    :title="t('quickRun.title')"
    test-id="quick-run-dialog"
    @close="quickRun.close()"
  >
    <div class="flex flex-col gap-4">
      <p class="text-small text-muted">{{ t('quickRun.subtitle') }}</p>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="flex flex-col gap-1 text-caption text-muted">
          <span>{{ t('quickRun.projectLabel') }}</span>
          <UiSelect v-model="selectedProjectId" :options="projectOptions" :label="t('quickRun.projectLabel')" />
        </label>

        <label class="flex flex-col gap-1 text-caption text-muted">
          <span>{{ t('quickRun.agentLabel') }}</span>
          <UiSelect v-model="selectedAgent" :options="agentOptions" :label="t('quickRun.agentLabel')" />
        </label>
      </div>

      <label class="flex flex-col gap-1 text-caption text-muted">
        <span>{{ t('quickRun.promptLabel') }}</span>
        <UiTextarea
          v-model="prompt"
          :rows="4"
          class="resize-y"
          :placeholder="t('quickRun.promptPlaceholder')"
          @keydown.ctrl.enter.prevent="submit"
          @keydown.meta.enter.prevent="submit"
        />
      </label>

      <UiCheckbox :checked="isolateWorktree" @change="isolateWorktree = !isolateWorktree">
        {{ t('quickRun.isolateWorktree') }}
      </UiCheckbox>

      <div
        v-if="quickRun.error"
        role="alert"
        class="rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-small text-danger"
      >
        {{ quickRun.error }}
      </div>

      <div v-if="activeRuns.length > 0" class="flex flex-col gap-2 border-t border-line pt-3">
        <span class="text-caption font-medium text-muted">{{ t('quickRun.recentTitle') }}</span>
        <div class="flex max-h-48 flex-col gap-2 overflow-y-auto">
          <div
            v-for="run in activeRuns"
            :key="run.id"
            class="flex flex-col gap-2 rounded-sm border border-line bg-surface-2 p-2.5"
          >
            <button
              type="button"
              class="cursor-pointer truncate text-left text-small font-medium text-ink hover:text-accent"
              @click="openRunThread(run.id)"
            >
              {{ run.prompt }}
            </button>
            <div class="flex flex-wrap items-center gap-1.5">
              <UiButton
                v-if="run.worktreePath"
                variant="quiet"
                size="sm"
                @press="quickRun.openDiff(run, $event)"
              >
                <UiIcon :icon="FileDiff" :size="13" />
                {{ t('quickRun.openDiff') }}
              </UiButton>
              <UiButton
                v-if="run.branch"
                variant="quiet"
                size="sm"
                :disabled="quickRun.busy"
                @press="quickRun.merge(run.projectId, run.id)"
              >
                <UiIcon :icon="GitMerge" :size="13" />
                {{ t('quickRun.merge') }}
              </UiButton>
              <UiButton
                v-if="run.branch"
                variant="quiet"
                size="sm"
                :disabled="quickRun.busy"
                @press="quickRun.promote(run.projectId, run.id)"
              >
                <UiIcon :icon="Layers" :size="13" />
                {{ t('quickRun.promote') }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :disabled="quickRun.busy"
                @press="quickRun.discard(run.projectId, run.id)"
              >
                <UiIcon :icon="Trash2" :size="13" />
                {{ t('quickRun.discard') }}
              </UiButton>
            </div>
          </div>
        </div>
      </div>
    </div>

    <template #footer>
      <UiButton variant="quiet" size="sm" @press="quickRun.close()">
        {{ t('quickRun.cancel') }}
      </UiButton>
      <UiButton
        variant="primary"
        size="sm"
        :disabled="quickRun.busy || !selectedProjectId || !prompt.trim()"
        @press="submit"
      >
        <UiIcon :icon="Zap" :size="14" />
        {{ quickRun.busy ? t('quickRun.starting') : t('quickRun.start') }}
      </UiButton>
    </template>
  </UiModal>
</template>
