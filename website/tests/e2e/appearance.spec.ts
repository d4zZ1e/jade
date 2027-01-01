import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'

const openThemeSettings = async (page: Page) => {
  await page.getByRole('button', { name: '设置', exact: true }).click()
  return page.locator('.settings-drawer')
}
const selectTheme = async (page: Page, label: string) => {
  const drawer = await openThemeSettings(page)
  await drawer.locator('.theme-mode-tabs .n-radio-button').filter({ hasText: label }).click()
  await page.keyboard.press('Escape')
}

test('租户页通过设置抽屉切换主题并在刷新后恢复', async ({ page }) => {
  await page.goto('/tenants')
  await selectTheme(page, '深色')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const drawer = await openThemeSettings(page)
  await expect(drawer.getByRole('radio', { name: '深色', exact: true })).toBeChecked()
  await page.keyboard.press('Escape')
  await selectTheme(page, '浅色')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('跟随系统且显式偏好不被系统变化覆盖', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('/tenants')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await selectTheme(page, '浅色')
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('存储不可用时设置抽屉仍能切换外观', async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(window, 'localStorage', {
      get: () => {
        throw new Error('storage unavailable')
      },
    }),
  )
  await page.goto('/tenants')
  await selectTheme(page, '深色')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
})

test('深色、配色与圆角设置同步应用到登录页', async ({ page }) => {
  await page.goto('/tenants')
  const readTokens = () =>
    page.evaluate(() => {
      const style = getComputedStyle(document.documentElement)
      return {
        background: style.getPropertyValue('--color-background').trim(),
        primary: style.getPropertyValue('--color-primary').trim(),
        radius: style.getPropertyValue('--radius-card').trim(),
      }
    })
  expect(await readTokens()).toEqual({
    background: '#FFFFFF',
    primary: '#2563EB',
    radius: '8px',
  })
  await expect(page.locator('.app-shell')).toHaveCSS('background-color', 'rgb(255, 255, 255)')
  await expect(page.locator('.sidebar')).toHaveCSS('background-color', 'rgb(255, 255, 255)')
  const drawer = await openThemeSettings(page)
  await drawer.locator('.theme-mode-tabs .n-radio-button').filter({ hasText: '深色' }).click()
  await drawer.getByRole('button', { name: '使用森屿绿配色' }).click()
  const slider = drawer.getByRole('slider', { name: '圆角大小' })
  await slider.focus()
  await slider.press('ArrowRight')
  await slider.press('ArrowRight')
  await page.keyboard.press('Escape')
  expect(await readTokens()).toEqual({
    background: '#071426',
    primary: '#63E2B7',
    radius: '12px',
  })
  await expect(page.locator('.sidebar')).toHaveCSS('background-color', 'rgb(7, 20, 38)')

  await page.evaluate(() => sessionStorage.removeItem('jade-scaffold:auth:v1'))
  await page.goto('/login')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(page.locator('html')).toHaveAttribute('data-variant', 'login')
  expect(await readTokens()).toEqual({
    background: '#071426',
    primary: '#63E2B7',
    radius: '12px',
  })
  await expect(page.locator('.login-card')).toHaveCSS('background-color', 'rgb(13, 29, 51)')
  await expect(page.locator('.login-card')).toHaveCSS('border-radius', '12px')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  expect(await readTokens()).toEqual({
    background: '#071426',
    primary: '#63E2B7',
    radius: '12px',
  })
})
