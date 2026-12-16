<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FileDiff, GitMerge, Layers, Trash2, X, Zap } from 'lucide-vue-next'
import { useQuickRun } from './useQuickRun'
import { useProjects } from '../projects/useProjects'
import { useRoster } from '../team/useRoster'
import { useFeed } from '../team/useFeed'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'

const { t } = useI18n()
const quickRun = useQuickRun()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const navigation = useNavigation()

const selectedProjectId = ref<number | null>(null)
const selectedAgent = ref<string>('')
const prompt = ref('')
const isolateWorktree = ref(true)

const availableAgents = computed(() => roster.agents)
const activeRuns = computed(() => quickRun.runs.filter((run) => run.status === 'running'))

watch(
  () => quickRun.isOpen,
  (open) => {
    if (!open) return
    selectedProjectId.value = projects.selected?.id ?? projects.projects[0]?.id ?? null
    selectedAgent.value = roster.agents[0]?.id ?? ''
    prompt.value = quickRun.initialPrompt
    isolateWorktree.value = true
  },
)

async function submit(): Promise<void> {
  if (!selectedProjectId.value || !prompt.value.trim() || quickRun.busy) return
  await quickRun.launch({
    projectId: selectedProjectId.value,
    prompt: prompt.value.trim(),
    agent: selectedAgent.value || null,
    isolateWorktree: isolateWorktree.value,
  })
}

function openRunThread(quickId: string): void {
  quickRun.close()
  feed.showScreen({ kind: 'thread', itemId: quickId })
  navigation.goTo('conversas')
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="quickRun.isOpen"
      class="fixed inset-0 z-50 flex items-start justify-center bg-overlay p-4 pt-16 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      data-testid="quick-run-dialog"
      @click.self="quickRun.close()"
      @keydown.esc="quickRun.close()"
    >
      <div class="flex w-full max-w-xl flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper">
        <div class="flex items-center justify-between gap-3">
          <div class="flex items-center gap-2">
            <UiIcon :icon="Zap" :size="18" class="text-accent" />
            <h2 class="text-card-title font-semibold text-ink">{{ t('quickRun.title') }}</h2>
          </div>
          <button
            type="button"
            :aria-label="t('common.close')"
            :title="t('common.close')"
            class="grid size-8 cursor-pointer place-items-center rounded-md text-muted transition-colors hover:bg-hover hover:text-ink focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
            @click="quickRun.close()"
          >
            <UiIcon :icon="X" :size="16" />
          </button>
        </div>

        <p class="text-small text-muted">{{ t('quickRun.subtitle') }}</p>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label class="flex flex-col gap-1 text-caption text-muted">
            <span>{{ t('quickRun.projectLabel') }}</span>
            <select
              v-model="selectedProjectId"
              class="rounded-sm border border-line bg-surface-2 px-2.5 py-1.5 text-control text-ink outline-none focus:border-accent"
            >
              <option v-for="proj in projects.projects" :key="proj.id" :value="proj.id">
                {{ proj.name }}
              </option>
            </select>
          </label>

          <label class="flex flex-col gap-1 text-caption text-muted">
            <span>{{ t('quickRun.agentLabel') }}</span>
            <select
              v-model="selectedAgent"
              class="rounded-sm border border-line bg-surface-2 px-2.5 py-1.5 text-control text-ink outline-none focus:border-accent"
            >
              <option v-for="agent in availableAgents" :key="agent.id" :value="agent.id">
                {{ agent.name }}
              </option>
            </select>
          </label>
        </div>

        <label class="flex flex-col gap-1 text-caption text-muted">
          <span>{{ t('quickRun.promptLabel') }}</span>
          <textarea
            v-model="prompt"
            rows="4"
            autofocus
            class="w-full resize-y rounded-sm border border-line bg-surface-2 p-2.5 text-control text-ink outline-none focus:border-accent"
            :placeholder="t('quickRun.promptPlaceholder')"
            @keydown.ctrl.enter.prevent="submit"
            @keydown.meta.enter.prevent="submit"
          />
        </label>

        <label class="flex cursor-pointer items-center gap-2 text-small text-ink">
          <input v-model="isolateWorktree" type="checkbox" class="accent-accent" />
          <span>{{ t('quickRun.isolateWorktree') }}</span>
        </label>

        <div
          v-if="quickRun.error"
          role="alert"
          class="rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-small text-danger"
        >
          {{ quickRun.error }}
        </div>

        <div class="flex items-center justify-end gap-2">
          <UiButton variant="quiet" size="sm" @press="quickRun.close()">
            {{ t('quickRun.cancel') }}
          </UiButton>
          <UiButton
            variant="primary"
            size="sm"
            :disabled="quickRun.busy || !selectedProjectId || !prompt.trim()"
            @click="submit"
          >
            <UiIcon :icon="Zap" :size="14" />
            {{ quickRun.busy ? t('quickRun.starting') : t('quickRun.start') }}
          </UiButton>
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
                  @click="quickRun.openDiff(run)"
                >
                  <UiIcon :icon="FileDiff" :size="13" />
                  {{ t('quickRun.openDiff') }}
                </UiButton>
                <UiButton
                  v-if="run.branch"
                  variant="quiet"
                  size="sm"
                  :disabled="quickRun.busy"
                  @click="quickRun.merge(run.projectId, run.id)"
                >
                  <UiIcon :icon="GitMerge" :size="13" />
                  {{ t('quickRun.merge') }}
                </UiButton>
                <UiButton
                  variant="quiet"
                  size="sm"
                  :disabled="quickRun.busy"
                  @click="quickRun.promote(run.projectId, run.id)"
                >
                  <UiIcon :icon="Layers" :size="13" />
                  {{ t('quickRun.promote') }}
                </UiButton>
                <UiButton
                  variant="quiet"
                  size="sm"
                  :disabled="quickRun.busy"
                  @click="quickRun.discard(run.projectId, run.id)"
                >
                  <UiIcon :icon="Trash2" :size="13" />
                  {{ t('quickRun.discard') }}
                </UiButton>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
