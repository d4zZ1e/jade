import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import AppProviders from '@/app/providers/AppProviders.vue'
import FeedbackPreview from '@/components/FeedbackPreview.vue'

let wrapper: VueWrapper | undefined
afterEach(() => {
  wrapper?.unmount()
  document.body.innerHTML = ''
})

describe.each([false, true])('全局 Provider dark=%s', (dark) => {
  it('在当前主题中显示中文消息和对话框', async () => {
    wrapper = mount(AppProviders, {
      props: { dark },
      slots: { default: FeedbackPreview },
      attachTo: document.body,
    })
    expect(document.documentElement.dataset.theme).toBe(dark ? 'dark' : 'light')
    await wrapper.findAll('button')[0]!.trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('全局消息已就绪')
    await wrapper.findAll('button')[1]!.trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('消息与对话框会跟随当前主题')
    expect(document.body.textContent).toContain('知道了')
  })
})
