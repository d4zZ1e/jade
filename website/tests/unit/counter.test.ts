import { describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import CounterExample from '@/components/examples/CounterExample.vue'
import { useCounterStore } from '@/stores/counter'
import { useAppearanceStore } from '@/stores/appearance'

describe('共享计数', () => {
  it('多个消费者同步，重置不影响主题，新会话清零', async () => {
    const pinia = createPinia()
    const first = mount(CounterExample, { global: { plugins: [pinia] } })
    const second = mount(CounterExample, { global: { plugins: [pinia] } })
    const appearance = useAppearanceStore()
    appearance.setMode('dark')
    await first.findAll('button')[0]!.trigger('click')
    await vi.waitFor(() => {
      expect(first.get('[data-testid="shared-count"]').text()).toBe('1')
      expect(second.get('[data-testid="shared-count"]').text()).toBe('1')
    })
    await second.findAll('button')[1]!.trigger('click')
    await vi.waitFor(() => {
      expect(first.get('[data-testid="shared-count"]').text()).toBe('0')
    })
    expect(appearance.mode).toBe('dark')
    first.unmount()
    second.unmount()
    setActivePinia(createPinia())
    expect(useCounterStore().count).toBe(0)
  })
})
