import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

export function useIntegerFormat() {
  const { locale } = useI18n()
  return computed(() => new Intl.NumberFormat(locale.value))
}
