import { onScopeDispose, ref } from 'vue'
import type { Profile } from '@/components/examples/profile-validation'
import { submitProfile } from '@/mocks/profile'

export const useProfileSubmission = () => {
  const pending = ref(false)
  const result = ref('')
  let controller: AbortController | undefined
  const cancel = () => {
    controller?.abort()
    controller = undefined
    pending.value = false
  }
  const submit = async (profile: Profile): Promise<boolean> => {
    if (pending.value) return false
    const current = new AbortController()
    controller = current
    pending.value = true
    result.value = ''
    try {
      await submitProfile({ ...profile }, current.signal)
      if (controller !== current) return false
      result.value = '示例提交成功，输入已保留。'
      return true
    } catch (error) {
      if (controller === current && !(error instanceof DOMException && error.name === 'AbortError'))
        result.value = '提交未完成，请再次尝试。'
      return false
    } finally {
      if (controller === current) {
        pending.value = false
        controller = undefined
      }
    }
  }
  onScopeDispose(cancel)
  return { pending, result, submit, cancel }
}
