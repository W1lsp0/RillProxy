<template>
  <template v-if="hasVisibleStyleItems">
    <div class="settings-section-label">{{ $t('appearance') }}</div>
    <div class="settings-grid">
      <SettingItem :setting-key="k.autoSwitchTheme">
        <div class="setting-item-label">{{ $t('autoSwitchTheme') }}</div>
        <input v-model="autoTheme" type="checkbox" class="toggle" />
      </SettingItem>
      <SettingItem :setting-key="k.defaultTheme">
        <div class="setting-item-label">{{ $t('defaultTheme') }}</div>
        <div class="join">
          <ThemeSelector class="join-item w-38!" v-model:value="defaultTheme" />
          <button class="btn btn-sm join-item" type="button" @click="customThemeModal = !customThemeModal">
            <PlusIcon class="h-4 w-4" />
          </button>
        </div>
        <CustomTheme v-model:value="customThemeModal" />
      </SettingItem>
      <SettingItem :setting-key="k.darkTheme" :when="autoTheme">
        <div class="setting-item-label">{{ $t('darkTheme') }}</div>
        <ThemeSelector v-model:value="darkTheme" />
      </SettingItem>
    </div>
  </template>
</template>

<script setup lang="ts">
import SettingItem from '@/components/settings/SettingItem.vue'
import { useIsSettingVisible } from '@/composables/use-setting-visibility'
import { GENERAL_ITEM_KEYS } from '@/config/settings-items'
import { autoTheme, darkTheme, defaultTheme } from '@/store/settings'
import { PlusIcon } from '@heroicons/vue/24/outline'
import { computed, ref } from 'vue'
import CustomTheme from './CustomTheme.vue'
import ThemeSelector from './ThemeSelector.vue'

const customThemeModal = ref(false)
const k = GENERAL_ITEM_KEYS
const isVisibleDefaultTheme = useIsSettingVisible(k.defaultTheme)
const isVisibleDarkTheme = useIsSettingVisible(k.darkTheme)
const isVisibleAutoSwitchTheme = useIsSettingVisible(k.autoSwitchTheme)
const hasVisibleStyleItems = computed(
  () =>
    isVisibleDefaultTheme.value ||
    isVisibleAutoSwitchTheme.value ||
    (autoTheme.value && isVisibleDarkTheme.value),
)
</script>
