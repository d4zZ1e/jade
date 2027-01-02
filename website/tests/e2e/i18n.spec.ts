import { expect, test } from './fixtures'
import type { Page } from '@playwright/test'

const openNavIfMobile = async (page: Page) => {
  if ((page.viewportSize()?.width ?? 1440) < 768) {
    await page.getByRole('button', { name: 'Open navigation' }).click()
  }
}

test('工作台切换语言后即时更新导航、表格与校验，刷新保持并可切回中文', async ({ page }) => {
  await page.goto('/tenants')
  await expect(page).toHaveTitle('租户管理 · Jade Scaffold')
  await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN')

  await page.getByRole('button', { name: '切换语言' }).click()
  await page.getByRole('menuitem', { name: 'English' }).click()

  await expect(page).toHaveTitle('Tenant Management · Jade Scaffold')
  await expect(page.locator('html')).toHaveAttribute('lang', 'en-US')
  await expect(page.getByRole('main', { name: 'Tenant Management', exact: true })).toBeVisible()
  await expect(page.getByRole('banner')).toContainText('Tenant Management')
  await expect(page.getByRole('heading', { name: 'Tenant list' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Create tenant', exact: true })).toBeVisible()
  await expect(page.getByRole('columnheader', { name: 'Tenant name' })).toBeVisible()
  await expect(page.getByRole('columnheader', { name: 'Status' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Edit 测试租户', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Disable 测试租户', exact: true })).toBeVisible()

  await page.getByRole('button', { name: 'Create tenant', exact: true }).click()
  const dialog = page.getByRole('dialog', { name: 'Create tenant', exact: true })
  await expect(dialog).toBeVisible()
  await dialog.getByRole('button', { name: 'Create tenant', exact: true }).click()
  await expect(dialog.locator('[aria-label="Please fix the form errors"]')).toBeVisible()
  await expect(page.locator('#tenant-code-error')).toContainText('Code must be 3–64 characters')
  await expect(page.locator('#tenant-name-error')).toContainText('Enter a tenant name')
  await dialog.getByRole('button', { name: 'Close dialog', exact: true }).click()
  await expect(dialog).toBeHidden()

  await openNavIfMobile(page)
  const navigation = page.getByRole('navigation', { name: 'Main navigation' })
  await navigation.getByRole('link', { name: 'User Management', exact: true }).click()
  await expect(page).toHaveURL('/users')
  await expect(page).toHaveTitle('User Management · Jade Scaffold')
  await expect(page.getByRole('main', { name: 'User Management', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'User list' })).toBeVisible()

  expect(
    await page.evaluate(
      () =>
        JSON.parse(localStorage.getItem('jade-scaffold:locale:v1') ?? 'null') as {
          locale?: string
        } | null,
    ),
  ).toEqual({ locale: 'en-US' })
  await page.reload()
  await expect(page).toHaveTitle('User Management · Jade Scaffold')
  await expect(page.getByRole('main', { name: 'User Management', exact: true })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'en-US')

  await page.getByRole('button', { name: 'Switch language' }).click()
  await page.getByRole('menuitem', { name: '简体中文' }).click()
  await expect(page).toHaveTitle('用户管理 · Jade Scaffold')
  await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN')
  await expect(page.getByRole('main', { name: '用户管理', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: '用户列表' })).toBeVisible()
})

test('独立登录页按持久化偏好显示英文并在刷新后保持', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('jade-scaffold:locale:v1', JSON.stringify({ locale: 'en-US' }))
    sessionStorage.removeItem('jade-scaffold:auth:v1')
    sessionStorage.setItem('jade:e2e:session-seeded', 'true')
  })
  await page.goto('/login')
  await expect(page.locator('html')).toHaveAttribute('lang', 'en-US')
  await expect(page).toHaveTitle('Sign in · Jade Scaffold')
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
  await expect(page.getByLabel('Username', { exact: true })).toBeVisible()
  await expect(page.getByLabel('Password', { exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Sign in', exact: true })).toBeVisible()

  await page.reload()
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
  await expect(page).toHaveTitle('Sign in · Jade Scaffold')
})
