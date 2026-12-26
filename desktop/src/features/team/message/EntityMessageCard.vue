<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useOpenTarget } from '../../sidePanel/useOpenTarget'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import { persistArtifactFile } from '../../artifacts/artifactApi'
import { useArtifactPresence } from '../../artifacts/useArtifactPresence'
import { fileUrlOf, isTemporaryArtifactPath, mediaKindOf } from '../../artifacts/preview/artifactMedia'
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
  project: 'M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z',
}
const PROTOTYPE_KIND = 'prototipo'
const CANVAS_DOT_GRID_STYLE = 'background-image: radial-gradient(var(--color-dot) 1.2px, transparent 1.2px); background-size: 14px 14px;'
const CHECK_ICON = 'm5 12 4.5 4.5L19 7'
const CARD_BASE =
  `group/card flex max-w-full cursor-pointer flex-col overflow-hidden rounded-md border border-line bg-surface text-left transition-all hover:border-graphite hover:shadow-paper ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const navigation = useNavigation()
const openTarget = useOpenTarget()
const artifactsStore = useArtifacts()
const projects = useProjects()
const feed = useFeed()
const presence = useArtifactPresence()
const persisting = ref(false)
const persistedPath = ref<string | null>(null)

const isPrototype = computed(() => props.card.type === 'artifact' && props.card.kind === PROTOTYPE_KIND)
const isRichPreview = computed(() => props.card.type === 'artifact')
const targetId = computed(() => props.card.targetId || props.card.id)
const removed = computed(() => props.card.type === 'artifact' && presence.isRemoved(targetId.value))
const liveArtifact = computed(() =>
  props.card.type === 'artifact'
    ? artifactsStore.documents.find((doc) => doc.id === targetId.value) ?? null
    : null,
)
const effectiveFilePath = computed(() => persistedPath.value ?? liveArtifact.value?.filePath ?? props.card.filePath)
const isTempArtifact = computed(() => props.card.type === 'artifact' && isTemporaryArtifactPath(effectiveFilePath.value))
const fileKind = computed(() => mediaKindOf(effectiveFilePath.value ?? undefined))
const fileUrl = computed(() => fileUrlOf(effectiveFilePath.value ?? undefined))
const fileIcon = computed(() =>
  props.card.type === 'artifact' && effectiveFilePath.value ? attachmentIcon(effectiveFilePath.value) : undefined,
)

const previewLines = computed(() => {
  const source = props.card.excerpt || props.card.subtitle || ''
  return source
    .split('\n')
    .map((line) => line.replace(/^#+\s*/, '').trim())
    .filter(Boolean)
    .slice(0, 4)
})

const typeLabel = computed(() => {
  if (props.card.type === 'artifact' && props.card.kind) {
    const key = `artifacts.kinds.${props.card.kind}`
    const translated = t(key)
    return translated === key ? props.card.kind : translated
  }
  return t(`entityCard.types.${props.card.type}`)
})

const badgeText = computed(() => {
  if (props.card.badge) return props.card.badge
  if (props.card.type === 'artifact') return t('artifacts.cardPreview.savedInArtifacts')
  return t(`entityCard.savedBadge.${props.card.type}`)
})

function openEntity(event?: MouseEvent): void {
  if (removed.value) return
  const target = props.card.targetId || props.card.id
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
    case 'channel':
      navigation.openConversation()
      break
    case 'artifact_group':
      navigation.openArtifactGroup(target)
      break
    case 'agent':
      navigation.goTo('agentes')
      break
    case 'project':
      navigation.goTo('projetos')
      break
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

function onCardKeydown(event: KeyboardEvent): void {
  if (event.target !== event.currentTarget) return
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    openEntity()
  }
}
</script>

<template>
  <div
    role="button"
    tabindex="0"
    :class="[CARD_BASE, isRichPreview ? 'w-68' : 'w-72', removed && 'opacity-70']"
    :data-removed="removed || undefined"
    :aria-label="t('entityCard.openAria', { type: typeLabel, title: card.title })"
    data-testid="entity-message-card"
    :data-entity-type="card.type"
    :data-entity-id="card.id"
    @click="openEntity"
    @keydown="onCardKeydown"
  >
    <div
      v-if="isPrototype"
      class="relative flex h-34 w-full items-center justify-center overflow-hidden bg-paper"
      :style="CANVAS_DOT_GRID_STYLE"
      data-testid="entity-prototype-preview"
    >
      <div class="flex h-20 w-32 flex-col overflow-hidden rounded-sm border border-line bg-surface shadow-paper" aria-hidden="true">
        <div class="flex h-3.5 items-center gap-1 border-b border-line px-1.5">
          <span class="size-1 rounded-full bg-accent" />
          <span class="size-1 rounded-full bg-graphite-soft" />
          <span class="size-1 rounded-full bg-graphite-soft" />
        </div>
        <div class="flex flex-1 flex-col gap-1.5 p-2">
          <div class="h-1.5 w-2/3 rounded-full bg-graphite-soft" />
          <div class="h-1.5 w-full rounded-full bg-graphite-soft opacity-60" />
          <div class="mt-auto h-3 w-1/3 rounded-sm bg-accent-soft" />
        </div>
      </div>
      <span class="absolute bottom-2 left-2.5 rounded-sm bg-surface px-1.5 py-0.5 font-mono text-tiny text-muted">{{ t('artifacts.cardPreview.prototypeCanvas') }}</span>
    </div>
    <div v-else-if="isRichPreview" class="relative flex h-34 w-full justify-center overflow-hidden bg-paper px-3.5 pt-3">
      <div class="flex w-full flex-col gap-1.5 rounded-t-sm border border-b-0 border-line bg-surface px-3 py-2.5">
        <p class="truncate text-caption font-semibold text-ink">{{ card.title }}</p>
        <img
          v-if="fileKind === 'image' && fileUrl"
          :src="fileUrl"
          :alt="card.title"
          class="h-20 w-full rounded-sm border border-line object-cover"
        />
        <div v-else-if="previewLines.length > 0" class="flex flex-col gap-1">
          <p
            v-for="(line, idx) in previewLines"
            :key="idx"
            class="truncate text-tiny leading-snug text-muted"
          >
            {{ line }}
          </p>
        </div>
        <div v-else class="flex flex-col gap-1.5 pt-1 opacity-55" aria-hidden="true">
          <div class="h-1.5 w-4/5 rounded-full bg-graphite-soft" />
          <div class="h-1.5 w-full rounded-full bg-graphite-soft" />
          <div class="h-1.5 w-2/3 rounded-full bg-graphite-soft" />
        </div>
      </div>
      <div
        class="pointer-events-none absolute inset-x-0 bottom-0 h-6 bg-gradient-to-b from-transparent to-surface-2"
        aria-hidden="true"
      />
    </div>

    <div
      :class="[
        'flex items-start gap-2.5 px-3 py-2.5',
        isRichPreview || isPrototype ? 'border-t border-line bg-surface-2' : 'bg-surface',
      ]"
    >
      <UiIcon :icon="fileIcon" :path="ICONS[card.type]" class="mt-0.5 size-4 shrink-0 text-muted" />
      <div class="flex min-w-0 flex-1 flex-col gap-1">
        <span :class="['line-clamp-2 text-label font-semibold leading-snug text-ink', removed && 'line-through']">
          {{ card.title }}
        </span>
        <p v-if="!isRichPreview && (card.subtitle || card.excerpt)" class="line-clamp-2 text-tiny leading-snug text-muted">
          {{ card.subtitle || card.excerpt }}
        </p>
        <div v-if="card.meta && card.meta.length > 0" class="flex flex-wrap gap-1 pt-0.5">
          <span
            v-for="(chip, idx) in card.meta"
            :key="idx"
            class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny text-muted"
          >
            {{ chip }}
          </span>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-1.5 pt-0.5 text-tiny text-muted">
          <span>
            {{ typeLabel }}
            <template v-if="card.tabCount && card.tabCount > 1">
              · {{ t('artifacts.cardPreview.tabsCount', { count: card.tabCount }) }}
            </template>
          </span>
          <span
            v-if="removed"
            class="inline-flex items-center rounded-full bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted"
            data-testid="entity-removed-badge"
          >
            {{ t('artifacts.cardPreview.removed') }}
          </span>
          <div v-else-if="isTempArtifact" class="flex items-center gap-1">
            <span
              class="inline-flex items-center rounded-full bg-warn-soft px-1.5 py-0.5 text-tiny font-medium text-warn-text"
              data-testid="entity-temp-badge"
            >
              {{ t('artifacts.cardPreview.temporary') }}
            </span>
            <button
              type="button"
              :disabled="persisting"
              class="cursor-pointer rounded-full border border-accent/40 bg-accent-soft px-1.5 py-0.5 text-tiny font-medium text-accent transition-colors hover:bg-accent hover:text-accent-ink disabled:opacity-50"
              data-testid="entity-save-artifact"
              @click.stop="saveTempArtifact"
            >
              {{ persisting ? t('artifacts.cardPreview.saving') : t('common.save') }}
            </button>
          </div>
          <span
            v-else-if="card.saved !== false"
            class="inline-flex items-center gap-1 rounded-full bg-ok-soft px-1.5 py-0.5 text-tiny font-medium text-ok"
            data-testid="entity-saved-badge"
          >
            <UiIcon :path="CHECK_ICON" class="size-2.5 shrink-0" />
            {{ badgeText }}
          </span>
        </div>
      </div>
    </div>
  </div>
</template>
