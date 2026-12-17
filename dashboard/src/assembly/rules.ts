import type { Rule, RuleProvider } from '@/types'
import { ref } from 'vue'
import { driver } from './driver'

export const rules = ref<Rule[]>([])
export const ruleProviderList = ref<RuleProvider[]>([])

let pendingFetch: Promise<void> | undefined

export const fetchRules = () => {
  if (pendingFetch) return pendingFetch

  const request = Promise.resolve()
    .then(() => driver().rules.fetch())
    .then((payload) => {
      rules.value = payload.rules
      ruleProviderList.value = payload.providers
    })

  const tracked = request.finally(() => {
    if (pendingFetch === tracked) pendingFetch = undefined
  })

  pendingFetch = tracked
  return tracked
}

export const toggleRuleDisabled = (rule: Rule, disabled: boolean) =>
  driver().rules.toggleDisabled(rule, disabled)

export const updateRuleProvider = (name: string) => driver().rules.updateProvider(name)
