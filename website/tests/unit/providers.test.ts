import { afterEach, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import AppProviders from '@/app/providers/AppProviders.vue'
import { NButton, NConfigProvider } from 'naive-ui'
import { getThemeOverrides, loginPalette, palettes } from '@/theme/tokens'

let wrapper: VueWrapper | undefined
afterEach(() => {
  wrapper?.unmount()
  document.body.innerHTML = ''
})

it('浅色工作台使用白色背景，登录页保持浅蓝白背景，深色使用蓝色主色', () => {
  expect(palettes.light.background).toBe('#FFFFFF')
  expect(loginPalette.background).toBe('#F3F7FF')
  expect(palettes.light.surface).toBe('#FFFFFF')
  expect(palettes.light.primary).toBe('#2563EB')
  expect(loginPalette.primary).toBe(palettes.light.primary)
  expect(getThemeOverrides('light').common?.buttonColor2Hover).not.toBe('#FFFFFF')
  expect(palettes.dark.primary).toBe('#60A5FA')
  expect(getThemeOverrides('light').Scrollbar?.color).toContain(palettes.light.primary)
  expect(getThemeOverrides('light').Scrollbar?.colorHover).toContain(palettes.light.primary)
  expect(getThemeOverrides('dark').Scrollbar?.color).toContain(palettes.dark.primary)
})

it('工作台与登录页使用同一套输入框边框与波纹覆盖', () => {
  const workspaceLightInput = getThemeOverrides('light', 'workspace').Input
  const loginInput = getThemeOverrides('light', 'login').Input
  expect(loginInput?.heightMedium).toBe('44px')
  expect(workspaceLightInput?.heightMedium).toBe('32px')
  expect(getThemeOverrides('light').common?.fontSize).toBe('13px')
  expect(getThemeOverrides('light', 'login').common?.fontSize).toBe('16px')
  expect(workspaceLightInput).toMatchObject({
    border: `1px solid ${palettes.light.controlBorder}`,
    borderHover: `1px solid ${palettes.light.primary}`,
    borderFocus: `2px solid ${palettes.light.primary}`,
    borderFocusError: `2px solid ${palettes.light.danger}`,
    boxShadowFocus: 'none',
    boxShadowFocusError: 'none',
  })
  expect(getThemeOverrides('dark').Input).toMatchObject({
    border: `1px solid ${palettes.dark.controlBorder}`,
    borderFocus: `2px solid ${palettes.dark.primary}`,
    borderFocusError: `2px solid ${palettes.dark.danger}`,
    boxShadowFocus: 'none',
    boxShadowFocusError: 'none',
  })
})

it('工作台应用预设配色与圆角，登录页保持固定蓝白外观', () => {
  const workspace = getThemeOverrides('light', 'workspace', 'emerald', 12)
  expect(workspace.common?.primaryColor).toBe('#15803D')
  expect(workspace.common?.borderRadius).toBe('12px')
  expect(workspace.Input?.borderFocus).toBe('2px solid #15803D')

  const login = getThemeOverrides('light', 'login', 'emerald', 12)
  expect(login.common?.primaryColor).toBe(loginPalette.primary)
  expect(login.common?.borderRadius).toBe('8px')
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
