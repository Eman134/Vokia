<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiConfirmDialog from '../../ui/UiConfirmDialog.vue'

const { t } = useI18n()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ accept: [] }>()

function accept(): void {
  open.value = false
  emit('accept')
}
</script>

<template>
  <UiConfirmDialog
    :open="open"
    :title="t('permissions.bypass.title')"
    :message="t('permissions.bypass.text')"
    :confirm-label="t('permissions.bypass.confirm')"
    test-id="bypass-warning"
    confirm-test-id="bypass-accept"
    @close="open = false"
    @confirm="accept"
  />
</template>
