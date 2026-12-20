<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { MEMORY_CATEGORIES, type MemoryCategory } from './learningApi'
import { categoryLabelKey } from './memoryCategory'
import { useLearningSuggestions } from './useLearningSuggestions'

const AUTO_CATEGORY = 'auto'
const TEXTAREA_CLASSES =
  'min-h-16 w-full resize-y rounded-md border border-line bg-surface px-2.5 py-2 text-caption text-ink placeholder:text-muted focus:border-ink focus:outline-none'

const { t } = useI18n()
const store = useLearningSuggestions()
const fact = ref('')
const category = ref<string>(AUTO_CATEGORY)

const categoryOptions = computed(() => [
  { label: t('memory.composer.autoCategory'), value: AUTO_CATEGORY },
  ...MEMORY_CATEGORIES.map((value) => ({ label: t(categoryLabelKey(value)), value })),
])
const canSave = computed(() => fact.value.trim() !== '' && !store.adding)

async function save(): Promise<void> {
  if (!canSave.value) return
  const chosen = category.value === AUTO_CATEGORY ? undefined : (category.value as MemoryCategory)
  if (await store.addMemory(fact.value.trim(), chosen)) {
    fact.value = ''
    category.value = AUTO_CATEGORY
  }
}
</script>

<template>
  <form class="flex flex-col gap-2" data-testid="memory-composer" @submit.prevent="save">
    <textarea
      v-model="fact"
      :class="TEXTAREA_CLASSES"
      :placeholder="t('memory.composer.placeholder')"
      :aria-label="t('memory.composer.aria')"
      @keydown.ctrl.enter.prevent="save"
      @keydown.meta.enter.prevent="save"
    />
    <div class="flex items-center justify-between gap-2">
      <UiSelect v-model="category" :options="categoryOptions" :label="t('memory.composer.categoryAria')" class="min-w-0 flex-1" />
      <UiButton variant="primary" size="lg" :disabled="!canSave" @press="save">
        {{ store.adding ? t('memory.list.saving') : t('memory.composer.add') }}
      </UiButton>
    </div>
  </form>
</template>
