<template>
  <template v-if="hasVisibleApplicationItems">
    <div class="settings-section-label">{{ $t('settingsSectionApplication') }}</div>
    <div class="settings-grid">
      <SettingItem :setting-key="k.actions">
        <div class="setting-item-label">{{ $t('dashboardSettings') }}</div>
        <DashboardSettings icon-only />
      </SettingItem>
      <LanguageSelect />
    </div>
  </template>

  <template v-if="hasVisibleNetworkItems">
    <div class="settings-section-label">{{ $t('settingsSectionNetworkData') }}</div>
    <div class="settings-grid">
      <SettingItem :setting-key="k.autoDisconnectIdleUDP">
        <div class="setting-item-label">
          {{ $t('autoDisconnectIdleUDP') }}
          <QuestionMarkCircleIcon
            class="h-4 w-4 cursor-pointer"
            @mouseenter="showTip($event, $t('autoDisconnectIdleUDPTip'))"
          />
        </div>
        <input
          v-model="autoDisconnectIdleUDP"
          type="checkbox"
          class="toggle"
        />
      </SettingItem>
      <SettingItem
        :setting-key="k.autoDisconnectIdleUDPTime"
        :when="autoDisconnectIdleUDP"
        class="settings-dependent-item"
      >
        <div class="setting-item-label">{{ $t('autoDisconnectIdleUDPTime') }}</div>
        <input
          v-model="autoDisconnectIdleUDPTime"
          type="number"
          class="input input-sm w-20"
        />
        mins
      </SettingItem>
    </div>
  </template>

  <template v-if="hasVisibleInteractionItems">
    <div class="settings-section-label">{{ $t('settingsSectionInteraction') }}</div>
    <div class="settings-grid">
      <SettingItem
        :setting-key="k.scrollAnimationEffect"
        :when="isMiddleScreen"
      >
        <div class="setting-item-label">{{ $t('scrollAnimationEffect') }}</div>
        <input
          v-model="scrollAnimationEffect"
          type="checkbox"
          class="toggle"
        />
      </SettingItem>
      <SettingItem
        :setting-key="k.swipeInPages"
        :when="isMiddleScreen"
      >
        <div class="setting-item-label">{{ $t('swipeInPages') }}</div>
        <input
          v-model="swipeInPages"
          type="checkbox"
          class="toggle"
        />
      </SettingItem>
      <SettingItem
        :setting-key="k.swipeInTabs"
        :when="isMiddleScreen && swipeInPages"
        class="settings-dependent-item"
      >
        <div class="setting-item-label">{{ $t('swipeInTabs') }}</div>
        <input
          v-model="swipeInTabs"
          type="checkbox"
          class="toggle"
        />
      </SettingItem>
      <SettingItem
        :setting-key="k.disablePullToRefresh"
        :when="isMiddleScreen"
      >
        <div class="setting-item-label">
          {{ $t('disablePullToRefresh') }}
          <QuestionMarkCircleIcon
            class="h-4 w-4 cursor-pointer"
            @mouseenter="showTip($event, $t('disablePullToRefreshTip'))"
          />
        </div>
        <input
          v-model="disablePullToRefresh"
          type="checkbox"
          class="toggle"
        />
      </SettingItem>
      <KeyboardShortcutsSettings v-if="!isMiddleScreen" />
      <SettingItem
        :setting-key="k.displayAllFeatures"
        :when="showDisplayAllFeatures"
      >
        <div class="setting-item-label">
          {{ $t('displayAllFeatures') }}
          <QuestionMarkCircleIcon
            class="h-4 w-4 cursor-pointer"
            @mouseenter="showTip($event, $t('displayAllFeaturesTip'))"
          />
        </div>
        <input
          v-model="displayAllFeatures"
          type="checkbox"
          class="toggle"
        />
      </SettingItem>
    </div>
  </template>
</template>

<script setup lang="ts">
import { showDisplayAllFeatures } from '@/assembly/backend'
import DashboardSettings from '@/components/common/DashboardSettings.vue'
import KeyboardShortcutsSettings from '@/components/settings/general/KeyboardShortcutsSettings.vue'
import LanguageSelect from '@/components/settings/general/LanguageSelect.vue'
import SettingItem from '@/components/settings/SettingItem.vue'
import { useIsSettingVisible } from '@/composables/use-setting-visibility'
import { GENERAL_ITEM_KEYS } from '@/config/settings-items'
import { useTooltip } from '@/composables/use-tooltip'
import { isMiddleScreen } from '@/helper/utils'
import {
  autoDisconnectIdleUDP,
  autoDisconnectIdleUDPTime,
  disablePullToRefresh,
  displayAllFeatures,
  scrollAnimationEffect,
  swipeInPages,
  swipeInTabs,
} from '@/store/settings'
import { QuestionMarkCircleIcon } from '@heroicons/vue/24/outline'
import { computed } from 'vue'

const { showTip } = useTooltip()
const k = GENERAL_ITEM_KEYS

const isVisibleActions = useIsSettingVisible(k.actions)
const isVisibleLanguage = useIsSettingVisible(k.language)
const isVisibleAutoDisconnectIdleUDP = useIsSettingVisible(k.autoDisconnectIdleUDP)
const isVisibleAutoDisconnectIdleUDPTime = useIsSettingVisible(k.autoDisconnectIdleUDPTime)
const isVisibleScrollAnimationEffect = useIsSettingVisible(k.scrollAnimationEffect)
const isVisibleSwipeInPages = useIsSettingVisible(k.swipeInPages)
const isVisibleSwipeInTabs = useIsSettingVisible(k.swipeInTabs)
const isVisibleDisablePullToRefresh = useIsSettingVisible(k.disablePullToRefresh)
const isVisibleShortcuts = useIsSettingVisible(k.keyboardShortcuts)
const isVisibleDisplayAllFeatures = useIsSettingVisible(k.displayAllFeatures)

const hasVisibleApplicationItems = computed(
  () => isVisibleActions.value || isVisibleLanguage.value,
)
const hasVisibleNetworkItems = computed(
  () =>
    isVisibleAutoDisconnectIdleUDP.value ||
    (autoDisconnectIdleUDP.value && isVisibleAutoDisconnectIdleUDPTime.value),
)
const hasVisibleInteractionItems = computed(
  () =>
    (isMiddleScreen.value &&
      (isVisibleScrollAnimationEffect.value ||
        isVisibleSwipeInPages.value ||
        (swipeInPages.value && isVisibleSwipeInTabs.value) ||
        isVisibleDisablePullToRefresh.value)) ||
    (!isMiddleScreen.value && isVisibleShortcuts.value) ||
    (showDisplayAllFeatures.value && isVisibleDisplayAllFeatures.value),
)

</script>
