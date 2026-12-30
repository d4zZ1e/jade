import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import AppProviders from '@/app/providers/AppProviders.vue'
import FeedbackPreview from '@/components/FeedbackPreview.vue'
import { NButton, NConfigProvider } from 'naive-ui'
import { loginPalette, palettes } from '@/theme/tokens'

let wrapper: VueWrapper | undefined
afterEach(() => {
  wrapper?.unmount()
  document.body.innerHTML = ''
})

it('登录外观覆盖深色配置，返回时恢复原工作台主题', async () => {
  wrapper = mount(AppProviders, {
    props: { dark: true, variant: 'login' },
    slots: { default: NButton },
    attachTo: document.body,
  })
  const provider = wrapper.findComponent(NConfigProvider)
  expect(provider.props('theme')).toBe(null)
  expect(provider.props('themeOverrides')?.common?.primaryColor).toBe(loginPalette.primary)
  expect(document.documentElement.style.getPropertyValue('--color-primary')).toBe(
    loginPalette.primary,
  )
  expect(document.documentElement.style.getPropertyValue('--color-background')).toBe(
    loginPalette.background,
  )
  expect(document.documentElement.dataset.theme).toBe('light')
  expect(document.documentElement.style.colorScheme).toBe('light')
  await wrapper.setProps({ variant: 'workspace' })
  expect(document.documentElement.dataset.theme).toBe('dark')
  expect(provider.props('themeOverrides')?.common?.primaryColor).toBe(palettes.dark.primary)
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
