<script setup lang="ts">
import { computed, ref } from 'vue'
import { ArrowUpRight } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useOpenTarget } from '../../sidePanel/useOpenTarget'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import { persistArtifactFile } from '../../artifacts/artifactApi'
import { useArtifactPresence } from '../../artifacts/useArtifactPresence'
import { isTemporaryArtifactPath } from '../../artifacts/preview/artifactMedia'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { attachmentIcon } from '../../attachments/attachmentIcons'
import { useProjects } from '../../projects/useProjects'
import { useFeed } from '../useFeed'
import type { EntityCardPayload, EntityCardType } from './entityCardBlock'

const props = defineProps<{ card: EntityCardPayload }>()

const ICONS: Record<EntityCardType, string> = {
  artifact: 'M7 3h7l5 5v13a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Zm7 0v5h5M9 13h6M9 17h4',
  plan: 'M9 5H7a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2M9 5a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2M9 5a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2m-6 9 2 2 4-4',
  backlog: 'M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6Zm4 4h8M8 14h5',
  sprint: 'M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1Zm0 0v7',
  milestone: 'M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1Zm0 0v7',
  memory: 'M12 3a7 7 0 0 0-4 12.75V18a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1v-2.25A7 7 0 0 0 12 3Zm-2 18h4',
  channel: 'M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10Z',
  artifact_group: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z',
  agent: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8a7 7 0 0 1 14 0',
  role: 'M12 3 4 7v6c0 5 3.5 8 8 8s8-3 8-8V7l-8-4Z',
  project: 'M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z',
}

const BUTTON_BASE =
  `group/entity inline-flex min-h-7 max-w-full items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 py-1 text-left text-caption text-ink transition-[color,background-color,border-color,transform] duration-150 ease-out motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const BUTTON_INTERACTIVE = 'cursor-pointer hover:border-graphite hover:bg-surface-2/70 active:translate-y-px'
const BUTTON_REMOVED = 'cursor-default opacity-65'
const SAVE_TEMP_CLASSES =
  `cursor-pointer rounded-md border border-accent/40 bg-accent-soft px-2 py-1 text-tiny font-medium text-accent transition-colors hover:bg-accent hover:text-accent-ink disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const navigation = useNavigation()
const openTarget = useOpenTarget()
const artifactsStore = useArtifacts()
const projects = useProjects()
const feed = useFeed()
const presence = useArtifactPresence()
const persisting = ref(false)
const persistedPath = ref<string | null>(null)

const targetId = computed(() => props.card.targetId || props.card.id)
const removed = computed(() => props.card.type === 'artifact' && presence.isRemoved(targetId.value))
const liveArtifact = computed(() =>
  props.card.type === 'artifact'
    ? artifactsStore.documents.find((doc) => doc.id === targetId.value) ?? null
    : null,
)
const effectiveFilePath = computed(() => persistedPath.value ?? liveArtifact.value?.filePath ?? props.card.filePath)
const isTempArtifact = computed(() => props.card.type === 'artifact' && isTemporaryArtifactPath(effectiveFilePath.value))
const fileIcon = computed(() =>
  props.card.type === 'artifact' && effectiveFilePath.value ? attachmentIcon(effectiveFilePath.value) : undefined,
)

const typeLabel = computed(() => {
  if (props.card.type === 'artifact' && props.card.kind) {
    const key = `artifacts.kinds.${props.card.kind}`
    const translated = t(key)
    return translated === key ? props.card.kind : translated
  }
  return t(`entityCard.types.${props.card.type}`)
})

const shortCode = computed(() => {
  if (props.card.type !== 'backlog') return ''
  return props.card.meta?.[0]?.trim() ?? ''
})

const displayTitle = computed(() => {
  if (props.card.type === 'channel' && !props.card.title.startsWith('#')) {
    return `#${props.card.title}`
  }
  return props.card.title
})

function openEntity(event?: MouseEvent): void {
  if (removed.value) return
  const target = targetId.value
  switch (props.card.type) {
    case 'artifact':
      openTarget.artifact(target, event)
      break
    case 'plan':
      navigation.openPlanArtifact(target)
      break
    case 'backlog':
      navigation.openCard(target)
      break
    case 'sprint':
    case 'milestone':
      navigation.goTo('backlog')
      break
    case 'memory':
      navigation.goTo('memoria')
      break
    case 'channel': {
      const numericId = Number(props.card.id)
      if (Number.isFinite(numericId) && numericId > 0) {
        feed.showScreen({ kind: 'channel', channel: numericId })
      } else if (props.card.targetId === 'geral' || props.card.title === 'geral') {
        feed.showScreen({ kind: 'channel', channel: 'geral' })
      }
      navigation.openConversation()
      break
    }
    case 'artifact_group':
      navigation.openArtifactGroup(target)
      break
    case 'agent':
      navigation.openAgent(target)
      break
    case 'role':
      navigation.openRole(target)
      break
    case 'project': {
      const numericId = Number(target)
      const project = Number.isFinite(numericId)
        ? projects.projects.find((item) => item.id === numericId)
        : undefined
      if (project) void navigation.enterProject(project)
      else navigation.goTo('projetos')
      break
    }
  }
}

async function saveTempArtifact(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || persisting.value) return
  persisting.value = true
  try {
    const updated = await persistArtifactFile(projectId, targetId.value)
    if (updated.filePath) persistedPath.value = updated.filePath
    await artifactsStore.load(projectId)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  } finally {
    persisting.value = false
  }
}
</script>

<template>
  <div class="inline-flex max-w-full items-center gap-1">
    <button
      type="button"
      :disabled="removed"
      :class="[BUTTON_BASE, removed ? BUTTON_REMOVED : BUTTON_INTERACTIVE]"
      :data-removed="removed || undefined"
      :aria-label="t('entityCard.openAria', { type: typeLabel, title: displayTitle })"
      :title="t('entityCard.openAria', { type: typeLabel, title: displayTitle })"
      data-testid="entity-message-card"
      :data-entity-type="card.type"
      :data-entity-id="card.id"
      @click="openEntity"
    >
      <UiIcon
        :icon="fileIcon"
        :path="ICONS[card.type]"
        class="size-3.5 shrink-0 text-muted transition-colors group-hover/entity:text-ink"
      />
      <span class="shrink-0 text-tiny font-medium text-muted">{{ typeLabel }}</span>
      <span v-if="shortCode" class="shrink-0 font-mono text-tiny text-muted">{{ shortCode }}</span>
      <span class="shrink-0 text-faint" aria-hidden="true">·</span>
      <span :class="['min-w-0 max-w-[36ch] truncate font-medium text-ink', removed && 'line-through']">
        {{ displayTitle }}
      </span>
      <span
        v-if="removed"
        class="shrink-0 rounded-full bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted"
        data-testid="entity-removed-badge"
      >
        {{ t('artifacts.cardPreview.removed') }}
      </span>
      <span
        v-else-if="isTempArtifact"
        class="shrink-0 rounded-full bg-warn-soft px-1.5 py-0.5 text-tiny font-medium text-warn-text"
        data-testid="entity-temp-badge"
      >
        {{ t('artifacts.cardPreview.temporary') }}
      </span>
      <ArrowUpRight
        v-if="!removed"
        class="size-3.5 shrink-0 text-muted transition-transform duration-150 group-hover/entity:translate-x-0.5 group-hover/entity:-translate-y-0.5 group-hover/entity:text-ink motion-reduce:transition-none"
        aria-hidden="true"
      />
    </button>
    <button
      v-if="!removed && isTempArtifact"
      type="button"
      :disabled="persisting"
      :class="SAVE_TEMP_CLASSES"
      data-testid="entity-save-artifact"
      @click="saveTempArtifact"
    >
      {{ persisting ? t('artifacts.cardPreview.saving') : t('common.save') }}
    </button>
  </div>
</template>
