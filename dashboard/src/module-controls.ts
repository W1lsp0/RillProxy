import { createEventHook } from '@vueuse/core'
import { ref } from 'vue'

export const activeFile = ref('')
export const hotspotState = ref('unknown')
export const openModuleControl = createEventHook<
  'service' | 'apps' | 'network' | 'wifi' | 'schedule' | 'hotspot' | 'restart'
>()
