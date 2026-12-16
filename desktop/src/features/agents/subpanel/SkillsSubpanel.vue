<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import LinkedPageSubpanel from './LinkedPageSubpanel.vue'
import type { SubpanelProps } from './subpanelTypes'

defineProps<SubpanelProps>()
const { t } = useI18n()
const navigation = useNavigation()
</script>

<template>
  <LinkedPageSubpanel :summary="t('agents.subpanel.skillsHint')" :action-label="t('agents.subpanel.openSkills')" @open="navigation.goTo('skills')" />
</template>
