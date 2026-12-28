<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiChip from '../../../ui/UiChip.vue'
import UiMarker from '../../../ui/UiMarker.vue'
import type { BacklogItem, BacklogTag } from '../backlogTypes'
import { SUGGESTED_TAGS, TAG_MAX_LENGTH, tagLabel, tagMarkerTone } from '../tags'
import { useBacklog } from '../useBacklog'

const props = defineProps<{ item: BacklogItem }>()
// O botão acionado sai do DOM com a ação; o diálogo pega o foco para Esc/Tab continuarem valendo.
const emit = defineEmits<{ keepFocus: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const adding = ref(false)
const newTag = ref('')

const suggestedTags = computed(() =>
  [...new Set([...SUGGESTED_TAGS, ...backlog.items.flatMap((current) => current.tags)])].filter(
    (tag) => !props.item.tags.includes(tag),
  ),
)

function addTag(raw: string): void {
  emit('keepFocus')
  backlog.addTags(props.item.id, [raw])
}

function removeTag(tag: BacklogTag): void {
  emit('keepFocus')
  backlog.removeTag(props.item.id, tag)
}

function submitNewTag(): void {
  addTag(newTag.value)
  newTag.value = ''
}
</script>

<template>
  <section class="flex flex-wrap items-center gap-1.5" :aria-label="t('backlog.modal.tagsAria')">
    <UiMarker
      v-for="tag in item.tags"
      :key="tag"
      :tone="tagMarkerTone(tag)"
      class="inline-flex items-center gap-1 text-meta whitespace-nowrap"
    >
      {{ tagLabel(tag) }}
      <button
        type="button"
        :class="['cursor-pointer rounded-sm px-0.5', INK_FOCUS_CLASSES]"
        :aria-label="t('backlog.modal.removeTagAria', { tag: tagLabel(tag) })"
        @click="removeTag(tag)"
      >×</button>
    </UiMarker>
    <UiChip kind="add" :label="t('backlog.modal.addTagChip')" @press="adding = !adding" />
  </section>
  <div v-if="adding" class="flex flex-wrap items-center gap-1.5">
    <UiChip v-for="tag in suggestedTags" :key="tag" kind="add" :label="`+ ${tagLabel(tag)}`" @press="addTag(tag)" />
    <input
      v-model="newTag"
      :maxlength="TAG_MAX_LENGTH"
      :aria-label="t('backlog.modal.newTagLabel')"
      :placeholder="t('backlog.modal.newTagLabel')"
      class="h-7 rounded-sm border border-line bg-surface px-2.5 text-label text-ink placeholder:text-faint"
      @keydown.enter.prevent="submitNewTag"
    />
  </div>
</template>
