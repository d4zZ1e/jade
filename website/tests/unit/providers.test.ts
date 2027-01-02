import { afterEach, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import AppProviders from '@/app/providers/AppProviders.vue'
import { NButton, NConfigProvider, darkTheme } from 'naive-ui'
import { applyDocumentTheme, getThemeOverrides, palettes } from '@/theme/tokens'

let wrapper: VueWrapper | undefined
afterEach(() => {
  wrapper?.unmount()
  document.body.innerHTML = ''
  vi.unstubAllGlobals()
})

it('浅色与深色使用统一语义配色，深色延续蓝色主色', () => {
  expect(palettes.light.background).toBe('#FFFFFF')
  expect(palettes.light.surface).toBe('#FFFFFF')
  expect(palettes.light.primary).toBe('#2563EB')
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
  expect(loginInput).toMatchObject({
    border: `1px solid ${palettes.light.controlBorder}`,
    borderHover: `1px solid ${palettes.light.primary}`,
    borderFocus: `2px solid ${palettes.light.primary}`,
    borderFocusError: `2px solid ${palettes.light.danger}`,
    boxShadowFocus: 'none',
    boxShadowFocusError: 'none',
  })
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

it('登录页同样应用预设配色与圆角', () => {
  const workspace = getThemeOverrides('light', 'workspace', 'emerald', 12)
  expect(workspace.common?.primaryColor).toBe('#15803D')
  expect(workspace.common?.borderRadius).toBe('12px')
  expect(workspace.Input?.borderFocus).toBe('2px solid #15803D')

  const login = getThemeOverrides('light', 'login', 'emerald', 12)
  expect(login.common?.primaryColor).toBe('#15803D')
  expect(login.common?.borderRadius).toBe('12px')
  expect(login.Input?.borderFocus).toBe('2px solid #15803D')
})

it('登录页遵循深色主题，切换回工作台保持同一外观', async () => {
  wrapper = mount(AppProviders, {
    props: { dark: true, variant: 'login' },
    slots: { default: NButton },
    attachTo: document.body,
  })
  const provider = wrapper.findComponent(NConfigProvider)
  expect(provider.props('theme')).toBe(darkTheme)
  expect(provider.props('themeOverrides')?.common?.primaryColor).toBe(palettes.dark.primary)
  expect(document.documentElement.style.getPropertyValue('--color-primary')).toBe(
    palettes.dark.primary,
  )
  expect(document.documentElement.style.getPropertyValue('--color-background')).toBe(
    palettes.dark.background,
  )
  expect(document.documentElement.dataset.theme).toBe('dark')
  expect(document.documentElement.style.colorScheme).toBe('dark')
  await wrapper.setProps({ variant: 'workspace' })
  expect(document.documentElement.dataset.theme).toBe('dark')
  expect(provider.props('themeOverrides')?.common?.primaryColor).toBe(palettes.dark.primary)
})

it('主题切换期间暂停过渡，渲染完成后恢复', () => {
  const frames: FrameRequestCallback[] = []
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
    frames.push(callback)
    return frames.length
  })
  vi.stubGlobal('cancelAnimationFrame', vi.fn())
  const root = document.documentElement
  root.classList.remove('theme-switching')
  delete root.dataset.theme

  applyDocumentTheme('light')
  expect(root.classList.contains('theme-switching')).toBe(false)

  applyDocumentTheme('dark')
  expect(root.dataset.theme).toBe('dark')
  expect(root.classList.contains('theme-switching')).toBe(true)
  frames.shift()?.(0)
  expect(root.classList.contains('theme-switching')).toBe(true)
  frames.shift()?.(16)
  expect(root.classList.contains('theme-switching')).toBe(false)
})
