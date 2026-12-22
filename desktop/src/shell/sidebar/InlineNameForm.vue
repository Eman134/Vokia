<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, X } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const props = defineProps<{ initial?: string; placeholder: string; submitLabel: string }>()
const emit = defineEmits<{ submit: [name: string]; cancel: [] }>()

const { t } = useI18n()
const name = ref(props.initial ?? '')
const field = ref<HTMLInputElement>()

onMounted(() => {
  field.value?.focus()
  field.value?.select()
})
</script>

<template>
  <form class="flex min-h-7 min-w-0 flex-1 items-center gap-1 rounded-md border border-accent bg-surface px-1.5" @submit.prevent="emit('submit', name)" @keydown.esc.stop="emit('cancel')">
    <input
      ref="field"
      v-model="name"
      type="text"
      :placeholder="placeholder"
      :aria-label="placeholder"
      class="min-w-0 flex-1 border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
    />
    <button type="submit" :class="`grid size-5 cursor-pointer place-items-center rounded-sm text-ok hover:bg-hover ${INK_FOCUS_CLASSES}`" :title="submitLabel" :aria-label="submitLabel">
      <Check class="size-3" />
    </button>
    <button type="button" :class="`grid size-5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`" :title="t('common.cancel')" :aria-label="t('common.cancel')" @click="emit('cancel')">
      <X class="size-3" />
    </button>
  </form>
</template>
