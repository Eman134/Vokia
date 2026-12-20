<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { currentLocale } from '../../i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import { fetchArtifactVersions, restoreArtifactVersion, type ArtifactDocument, type ArtifactVersion } from '../artifacts/artifactApi'
import { useProjects } from '../projects/useProjects'
import { useRoster } from '../team/useRoster'
import { listPrototypeTurns, undoPrototypeTurn, type PrototypeTurn } from './prototypeApi'
import { diffPrototypeBodies, summarizeChanges, type PrototypeChanges } from './prototypeChanges'
import PrototypeHistoryDetails from './PrototypeHistoryDetails.vue'
import { SIDE_PANEL_WIDTH_REM } from './prototypeLayout'
import { usePrototypeEditor } from './usePrototypeEditor'

const props = defineProps<{ document: ArtifactDocument }>()
const emit = defineEmits<{ updated: [doc: ArtifactDocument]; status: [text: string, error: boolean]; close: [] }>()

const PASSIVE_AUTHORS = new Set(['user', 'undo'])
const ACTION_CLASSES = `cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny font-medium text-muted hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const editor = usePrototypeEditor()
const versions = ref<ArtifactVersion[]>([])
const turns = ref(new Map<number, PrototypeTurn>())
const expanded = ref<number | null>(null)
const busy = ref(false)

const lastAgentTurn = computed(() => {
  const latest = versions.value[0]
  return latest?.author && !PASSIVE_AUTHORS.has(latest.author) ? latest.author : null
})

// A versão guarda o estado de antes de uma gravação; o que mudou é a diferença até a versão seguinte (ou o documento atual).
const changesByVersion = computed(() => {
  const result = new Map<number, PrototypeChanges>()
  versions.value.forEach((version, index) => {
    const after = index === 0 ? props.document : versions.value[index - 1]!
    result.set(version.id, diffPrototypeBodies(version, after))
  })
  return result
})

const titleOf = (version: ArtifactVersion): string =>
  summarizeChanges(changesByVersion.value.get(version.id)!, t) || version.label || t('prototype.history.untitled')

const authorName = (author?: string) => (!author || author === 'user' ? t('prototype.you') : author === 'undo' ? t('prototype.history.undo') : roster.nameOf(author))
const timeOf = (ms: number) => new Date(ms).toLocaleString(currentLocale(), { dateStyle: 'short', timeStyle: 'short' })

async function load(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  try {
    const [loaded, loadedTurns] = await Promise.all([
      fetchArtifactVersions(projectId, props.document.id),
      listPrototypeTurns(projectId, props.document.id),
    ])
    versions.value = loaded
    turns.value = new Map(loadedTurns.map((turn) => [turn.versionId, turn]))
  } catch (error) {
    emit('status', String(error), true)
  }
}

async function guarded(task: (projectId: number) => Promise<void>): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || busy.value) return
  busy.value = true
  try {
    await task(projectId)
    editor.comparing = null
    await load()
  } catch (error) {
    emit('status', error instanceof Error ? error.message : String(error), true)
  } finally {
    busy.value = false
  }
}

function undoTurn(agent: string): Promise<void> {
  return guarded(async (projectId) => {
    await undoPrototypeTurn(projectId, props.document.id, agent)
    emit('status', t('prototype.history.undone', { agent: authorName(agent) }), false)
  })
}

function restore(version: ArtifactVersion): Promise<void> {
  return guarded(async (projectId) => emit('updated', await restoreArtifactVersion(projectId, props.document.id, version.id)))
}

watch(() => [props.document.id, props.document.updatedAt], () => void load(), { immediate: true })
</script>

<template>
  <aside class="flex shrink-0 flex-col overflow-y-auto border-l border-line bg-surface" :style="{ width: `${SIDE_PANEL_WIDTH_REM}rem` }" data-testid="prototype-history-panel" @keydown.escape.stop="emit('close')">
    <div class="flex items-center justify-between border-b border-line px-3 py-2">
      <span class="text-caption font-semibold text-ink">{{ t('prototype.history.title') }}</span>
      <button type="button" :class="ACTION_CLASSES" :aria-label="t('common.close')" @click="emit('close')">×</button>
    </div>
    <div v-if="lastAgentTurn" class="border-b border-line p-3">
      <UiButton variant="quiet" size="sm" :disabled="busy" data-testid="prototype-undo-turn" @press="undoTurn(lastAgentTurn)">
        {{ t('prototype.history.undoTurn', { agent: authorName(lastAgentTurn) }) }}
      </UiButton>
    </div>
    <ol class="flex flex-col py-1">
      <li v-for="version in versions" :key="version.id" class="flex flex-col gap-0.5 px-3 py-2 hover:bg-hover" :class="editor.comparing?.id === version.id ? 'bg-accent-soft' : ''">
        <span class="line-clamp-2 text-caption text-ink" :title="titleOf(version)">{{ titleOf(version) }}</span>
        <span class="text-tiny text-muted">{{ authorName(version.author) }} · {{ timeOf(version.createdAt) }}</span>
        <div class="flex gap-1 pt-0.5">
          <button type="button" :class="ACTION_CLASSES" :aria-pressed="editor.comparing?.id === version.id" @click="editor.comparing = editor.comparing?.id === version.id ? null : version">
            {{ t('prototype.history.compare') }}
          </button>
          <button type="button" :class="ACTION_CLASSES" :disabled="busy" @click="restore(version)">{{ t('prototype.history.restore') }}</button>
          <button type="button" :class="ACTION_CLASSES" :aria-expanded="expanded === version.id" data-testid="prototype-history-details-toggle" @click="expanded = expanded === version.id ? null : version.id">
            {{ expanded === version.id ? t('prototype.history.hideDetails') : t('prototype.history.details') }}
          </button>
        </div>
        <PrototypeHistoryDetails v-if="expanded === version.id" :label="version.label" :changes="changesByVersion.get(version.id)!" :turn="turns.get(version.id) ?? null" />
      </li>
      <li v-if="versions.length === 0" class="px-3 py-2 text-tiny text-muted">{{ t('prototype.history.empty') }}</li>
    </ol>
  </aside>
</template>
