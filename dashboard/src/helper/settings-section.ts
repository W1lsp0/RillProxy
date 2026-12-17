import { DEFAULT_SETTINGS_MENU_ORDER, SETTINGS_CATEGORIES } from '@/config/settings-items'
import { isSettingVisible } from '@/helper/settings'
import { computed } from 'vue'

export const visibleSectionKeys = computed(() =>
  DEFAULT_SETTINGS_MENU_ORDER.filter(
    (key) => SETTINGS_CATEGORIES.some((category) => category.key === key) && isSettingVisible(key),
  ),
)
