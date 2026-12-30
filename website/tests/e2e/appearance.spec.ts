import { expect, test } from '@playwright/test'

test('显式主题切换与刷新恢复', async ({ page }) => {
  await page.goto('/settings')
  await page.getByText('深色', { exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.getByRole('radio', { name: /^深色/ })).toBeChecked()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByText('浅色', { exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('跟随系统，显式选择不被系统变化覆盖', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('/settings')
  await expect(page.getByRole('radio', { name: /^跟随系统/ })).toBeChecked()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await page.getByText('浅色', { exact: true }).click()
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('存储被禁用时仍可切换', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', {
      get: () => {
        throw new Error('storage unavailable')
      },
    })
  })
  await page.goto('/settings')
  await page.getByText('深色', { exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
})

test('工作台浅色与登录页使用一致的蓝白配色', async ({ page }) => {
  const readTokens = () =>
    page.evaluate(() => {
      const style = getComputedStyle(document.documentElement)
      return {
        background: style.getPropertyValue('--color-background').trim(),
        introSurface: style.getPropertyValue('--color-intro-surface').trim(),
        surface: style.getPropertyValue('--color-surface').trim(),
        text: style.getPropertyValue('--color-text').trim(),
        primary: style.getPropertyValue('--color-primary').trim(),
        divider: style.getPropertyValue('--color-divider').trim(),
        focusRing: style.getPropertyValue('--color-focus-ring').trim(),
      }
    })
  await page.goto('/')
  const workspace = await readTokens()
  expect(workspace).toEqual({
    background: '#F3F7FF',
    introSurface: '#EEF4FF',
    surface: '#FFFFFF',
    text: '#172554',
    primary: '#2563EB',
    divider: '#DBE6F8',
    focusRing: '#1D4ED8',
  })
  await page.goto('/login')
  expect(await readTokens()).toEqual(workspace)
})

test('深色工作台保持蓝色主色', async ({ page }) => {
  await page.goto('/settings')
  await page.getByText('深色', { exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const tokens = await page.evaluate(() => {
    const style = getComputedStyle(document.documentElement)
    return {
      background: style.getPropertyValue('--color-background').trim(),
      primary: style.getPropertyValue('--color-primary').trim(),
    }
  })
  expect(tokens).toEqual({ background: '#071426', primary: '#60A5FA' })
})

test('主题选择卡片使用统一外框波纹', async ({ page }) => {
  await page.goto('/settings')
  const option = page.locator('.theme-option').first()
  await page.getByRole('radio', { name: /^浅色/ }).focus()
  expect(
    await option.evaluate((element) => ({
      before: getComputedStyle(element, '::before').animationName,
      after: getComputedStyle(element, '::after').animationName,
      color: getComputedStyle(element, '::before').borderTopColor,
      pointerEvents: getComputedStyle(element, '::before').pointerEvents,
    })),
  ).toEqual({
    before: 'control-ripple',
    after: 'control-ripple',
    color: 'rgb(37, 99, 235)',
    pointerEvents: 'none',
  })
})
