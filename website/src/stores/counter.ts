import { ref } from 'vue'
import { defineStore } from 'pinia'

export const useCounterStore = defineStore('counter', () => {
  const count = ref(0)
  const increment = () => {
    count.value += 1
  }
  const reset = () => {
    count.value = 0
  }
  return { count, increment, reset }
})
