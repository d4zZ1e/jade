import { watch } from 'vue'
import type { Ref } from 'vue'
import { useMessage } from 'naive-ui'

export const useOperationMessage = (success?: Readonly<Ref<string>>) => {
  const message = useMessage()
  if (success) {
    watch(success, (content) => {
      if (content) message.success(content)
    })
  }
  return message
}
