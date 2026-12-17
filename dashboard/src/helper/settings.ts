import { hiddenSettingsItems } from '@/store/settings'
import { ref } from 'vue'

const renderedSettingCounts = ref<Record<string, number>>({})

export function registerRenderedSetting(key: string): () => void {
  renderedSettingCounts.value = {
    ...renderedSettingCounts.value,
    [key]: (renderedSettingCounts.value[key] ?? 0) + 1,
  }

  return () => {
    const next = { ...renderedSettingCounts.value }
    const count = (next[key] ?? 1) - 1
    if (count > 0) next[key] = count
    else delete next[key]
    renderedSettingCounts.value = next
  }
}

export function isSettingRendered(key: string): boolean {
  return !!renderedSettingCounts.value[key]
}

export function isSettingVisible(key: string): boolean {
  return !hiddenSettingsItems.value[key]
}
