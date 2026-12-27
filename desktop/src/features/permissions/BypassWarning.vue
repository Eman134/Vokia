<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiConfirmDialog from '../../ui/UiConfirmDialog.vue'

const props = withDefaults(defineProps<{ scope?: 'global' | 'project' | 'screen' }>(), {
  scope: 'project',
})

const { t } = useI18n()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ accept: [] }>()

const message = computed(() => {
  if (props.scope === 'global') return t('permissions.bypass.textGlobal')
  if (props.scope === 'screen') return t('permissions.bypass.textScreen')
  return t('permissions.bypass.text')
})

function accept(): void {
  open.value = false
  emit('accept')
}
</script>

<template>
  <UiConfirmDialog
    :open="open"
    :title="t('permissions.bypass.title')"
    :message="message"
    :confirm-label="t('permissions.bypass.confirm')"
    test-id="bypass-warning"
    confirm-test-id="bypass-accept"
    @close="open = false"
    @confirm="accept"
  />
</template>
