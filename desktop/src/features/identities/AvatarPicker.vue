<script setup lang="ts">
import { computed, nextTick, onScopeDispose, ref, watch } from 'vue'
import UiButton from '../../ui/UiButton.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import {
  CANCEL_PROFILE_LABEL,
  EXPRESSION_LABELS,
  NEW_PROFILE_LABEL,
  PROFILE_COLOR_LABEL,
  PROFILE_EXPRESSION_LABEL,
  PROFILE_NAME_LABEL,
  PROFILE_PREVIEW_EMOTIONS_LABEL,
  PROFILE_PREVIEW_LABEL,
  PROFILE_SHAPE_LABEL,
  SAVE_PROFILE_LABEL,
} from './avatarPickerCopy'
import {
  AVATAR_COLORS,
  AVATAR_SHAPES,
  BASE_AVATAR_EXPRESSIONS,
  renderAvatarArt,
  type AvatarExpression,
  type AvatarShapeId,
  type BaseAvatarExpression,
} from './avatarProfiles'
import { AvatarProfileError, useAvatarProfiles } from './useAvatarProfiles'

const AVATAR_SIZE = 40
const PREVIEW_SIZE = 56
const PREVIEW_PROFILE_ID = 'previa'
const DEFAULT_SHAPE: AvatarShapeId = 'gota'
const DEFAULT_EXPRESSION: BaseAvatarExpression = 'feliz'
const PREVIEW_EMOTION_TIMEOUT_MS = 3000
const ALL_PREVIEW_EXPRESSIONS = Object.keys(EXPRESSION_LABELS) as AvatarExpression[]

const props = withDefaults(defineProps<{ labelId: string; unavailable?: Readonly<Record<string, string>> }>(), {
  unavailable: () => ({}),
})
const selected = defineModel<string>({ required: true })

const IN_USE_TEXT = 'em uso por'

function ownerOf(id: string): string | undefined {
  return props.unavailable[id]
}

function labelOf(profile: { id: string; nome: string }): string {
  const owner = ownerOf(profile.id)
  return owner === undefined ? profile.nome : `${profile.nome}, ${IN_USE_TEXT} ${owner}`
}

const store = useAvatarProfiles()
const hasFreeAvatar = computed(() => store.all.some((profile) => ownerOf(profile.id) === undefined))

function isDisabled(id: string): boolean {
  return hasFreeAvatar.value && ownerOf(id) !== undefined
}
const group = ref<HTMLElement>()
const creator = ref<HTMLElement>()
const addButton = ref<HTMLElement>()
const creating = ref(false)
const draftName = ref('')
const draftShape = ref<AvatarShapeId>(DEFAULT_SHAPE)
const draftColor = ref(AVATAR_COLORS[0].id)
const draftExpression = ref<BaseAvatarExpression>(DEFAULT_EXPRESSION)
const previewEmotion = ref<AvatarExpression | null>(null)
const creatorError = ref<string | null>(null)
const saving = ref(false)
let previewTimer: ReturnType<typeof setTimeout> | null = null

function clearPreviewTimer(): void {
  if (previewTimer !== null) {
    clearTimeout(previewTimer)
    previewTimer = null
  }
}

onScopeDispose(clearPreviewTimer)

function togglePreviewEmotion(expression: AvatarExpression): void {
  clearPreviewTimer()
  if (previewEmotion.value === expression) {
    previewEmotion.value = null
    return
  }
  previewEmotion.value = expression
  previewTimer = setTimeout(() => {
    previewEmotion.value = null
    previewTimer = null
  }, PREVIEW_EMOTION_TIMEOUT_MS)
}

const activePreviewExpression = computed(() => previewEmotion.value ?? draftExpression.value)

const shapeOptions = AVATAR_SHAPES.map((shape) => ({ label: shape.label, value: shape.id }))
const shapeExpressions = computed(() => {
  const faces = AVATAR_SHAPES.find((shape) => shape.id === draftShape.value)?.faces ?? {}
  return BASE_AVATAR_EXPRESSIONS.filter((expression) => faces[expression] !== undefined)
})
const expressionOptions = computed(() =>
  shapeExpressions.value.map((expression) => ({ label: EXPRESSION_LABELS[expression], value: expression })),
)
const previewArt = computed(() =>
  renderAvatarArt({
    id: PREVIEW_PROFILE_ID,
    nome: draftName.value,
    forma: draftShape.value,
    cor: draftColor.value,
    expressao: activePreviewExpression.value,
  }),
)

watch(draftShape, () => {
  if (!shapeExpressions.value.includes(draftExpression.value)) draftExpression.value = DEFAULT_EXPRESSION
})

watch(draftExpression, () => {
  clearPreviewTimer()
  previewEmotion.value = null
})

function moveAvatar(event: KeyboardEvent, step: number): void {
  event.preventDefault()
  const profiles = store.all
  let index = profiles.findIndex((profile) => profile.id === selected.value)
  let next = profiles[index]
  // Pula avatares em uso; a volta completa garante parar caso todos estejam indisponíveis.
  for (let tries = 0; tries < profiles.length; tries++) {
    index = (index + step + profiles.length) % profiles.length
    next = profiles[index]
    if (ownerOf(next.id) === undefined) break
  }
  if (ownerOf(next.id) !== undefined) return
  selected.value = next.id
  group.value?.querySelector<HTMLElement>(`[data-avatar="${next.id}"]`)?.focus()
}

async function openCreator(): Promise<void> {
  creating.value = true
  await nextTick()
  creator.value?.querySelector('input')?.focus()
}

function closeCreator(): void {
  clearPreviewTimer()
  previewEmotion.value = null
  creating.value = false
  draftName.value = ''
  draftShape.value = DEFAULT_SHAPE
  draftColor.value = AVATAR_COLORS[0].id
  draftExpression.value = DEFAULT_EXPRESSION
  creatorError.value = null
}

async function cancelCreator(): Promise<void> {
  closeCreator()
  await nextTick()
  addButton.value?.focus()
}

async function dismissLoadNotice(): Promise<void> {
  store.dismissLoadNotice()
  await nextTick()
  const active = group.value?.querySelector<HTMLElement>(`[data-avatar="${selected.value}"]`)
  ;(active ?? group.value?.querySelector<HTMLElement>('[data-avatar]'))?.focus()
}

async function dismissCreatorError(): Promise<void> {
  creatorError.value = null
  await nextTick()
  creator.value?.querySelector('input')?.focus()
}

async function saveProfile(): Promise<void> {
  if (saving.value) return
  saving.value = true
  creatorError.value = null
  try {
    const profile = await store.create({
      nome: draftName.value,
      forma: draftShape.value,
      cor: draftColor.value,
      expressao: draftExpression.value,
    })
    selected.value = profile.id
    closeCreator()
    await nextTick()
    group.value?.querySelector<HTMLElement>(`[data-avatar="${profile.id}"]`)?.focus()
  } catch (error) {
    creatorError.value = error instanceof AvatarProfileError ? error.message : String(error)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <UiNotice v-if="store.loadNotice !== null" :text="store.loadNotice" @close="dismissLoadNotice()" />
    <div class="flex flex-wrap gap-1.5">
    <div ref="group" role="radiogroup" :aria-labelledby="labelId" class="contents">
      <button
        v-for="profile in store.all"
        :key="profile.id"
        type="button"
        role="radio"
        :data-avatar="profile.id"
        :aria-checked="selected === profile.id"
        :aria-label="labelOf(profile)"
        :title="ownerOf(profile.id) === undefined ? undefined : labelOf(profile)"
        :disabled="isDisabled(profile.id)"
        :tabindex="selected === profile.id ? 0 : -1"
        class="rounded-md p-1 disabled:opacity-40"
        :class="[INK_FOCUS_CLASSES, selected === profile.id ? HAND_SELECTED_CLASSES : 'border border-line']"
        @click="selected = profile.id"
        @keydown.right="moveAvatar($event, 1)"
        @keydown.down="moveAvatar($event, 1)"
        @keydown.left="moveAvatar($event, -1)"
        @keydown.up="moveAvatar($event, -1)"
      >
        <svg :width="AVATAR_SIZE" :height="AVATAR_SIZE" viewBox="0 0 64 64" aria-hidden="true">
          <g v-html="renderAvatarArt(profile)" />
        </svg>
      </button>
    </div>
    <button
      ref="addButton"
      type="button"
      :aria-label="NEW_PROFILE_LABEL"
      :disabled="creating"
      class="grid size-12.5 cursor-pointer place-items-center rounded-md border border-dashed border-line text-control text-muted enabled:hover:bg-hover enabled:hover:text-ink disabled:cursor-default disabled:opacity-40" :class="INK_FOCUS_CLASSES"
      @click="openCreator()"
    >
      +
    </button>
    </div>
    <div
      v-if="creating"
      ref="creator"
      class="flex flex-col gap-3 rounded-md border border-line p-3"
      @keydown.esc.stop="cancelCreator()"
    >
      <div @keydown.enter.prevent="saveProfile()">
        <UiField v-model="draftName" :label="PROFILE_NAME_LABEL" />
      </div>
      <UiSegmented v-model="draftShape" :options="shapeOptions" :label="PROFILE_SHAPE_LABEL" wrap />
      <div role="group" :aria-label="PROFILE_COLOR_LABEL" class="flex flex-wrap gap-1.5">
        <button
          v-for="color in AVATAR_COLORS"
          :key="color.id"
          type="button"
          :aria-pressed="draftColor === color.id"
          :aria-label="color.label"
          :style="{ backgroundColor: color.base }"
          class="size-6 cursor-pointer rounded-full hover:opacity-80"
          :class="[INK_FOCUS_CLASSES, draftColor === color.id ? 'ring-2 ring-accent ring-offset-2' : 'border border-line']"
          @click="draftColor = color.id"
        />
      </div>
      <UiSegmented v-model="draftExpression" :options="expressionOptions" :label="PROFILE_EXPRESSION_LABEL" wrap />
      <div class="flex flex-wrap items-center gap-3">
        <svg
          :width="PREVIEW_SIZE"
          :height="PREVIEW_SIZE"
          viewBox="0 0 64 64"
          role="img"
          :aria-label="PROFILE_PREVIEW_LABEL"
          data-drop-animated="true"
          :data-drop-emotion="activePreviewExpression"
          class="shrink-0"
        >
          <g v-html="previewArt" />
        </svg>
        <div role="group" :aria-label="PROFILE_PREVIEW_EMOTIONS_LABEL" class="flex flex-wrap gap-1">
          <button
            v-for="expression in ALL_PREVIEW_EXPRESSIONS"
            :key="expression"
            type="button"
            :aria-pressed="activePreviewExpression === expression"
            class="cursor-pointer rounded-sm border px-2 py-0.5 text-tiny transition-colors"
            :class="[
              INK_FOCUS_CLASSES,
              activePreviewExpression === expression
                ? 'border-accent bg-accent-soft text-ink font-semibold'
                : 'border-line text-muted hover:bg-hover hover:text-ink',
            ]"
            @click="togglePreviewEmotion(expression)"
          >
            {{ EXPRESSION_LABELS[expression] }}
          </button>
        </div>
      </div>
      <UiNotice v-if="creatorError !== null" :text="creatorError" @close="dismissCreatorError()" />
      <div class="flex justify-end gap-2">
        <UiButton variant="quiet" size="lg" @press="cancelCreator()">{{ CANCEL_PROFILE_LABEL }}</UiButton>
        <UiButton variant="primary" size="lg" :disabled="draftName.trim() === '' || saving" @press="saveProfile()">
          {{ SAVE_PROFILE_LABEL }}
        </UiButton>
      </div>
    </div>
  </div>
</template>
