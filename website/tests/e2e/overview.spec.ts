import { expect, tenantOverviewFixture, test } from './fixtures'
import type { Page } from '@playwright/test'
import { messageToast } from './helpers'

const authSessionKey = 'jade-scaffold:auth:v1'
const seedSession = async (page: Page, permissions: string[]) => {
  await page.addInitScript(({ key, value }) => sessionStorage.setItem(key, JSON.stringify(value)), {
    key: authSessionKey,
    value: {
      user: { id: '9007199254740993', name: 'Jade' },
      workspaces: [
        { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' },
        {
          id: 'tenant:1001',
          scope: 'TENANT',
          tenantId: '1001',
          name: '测试租户',
        },
      ],
      defaultWorkspaceId: 'tenant:1001',
      selectedWorkspaceId: 'tenant:1001',
      accessToken: 'e2e-access',
      refreshToken: 'e2e-refresh',
      accessExpiresAt: Date.now() + 86400000,
      refreshExpiresAt: Date.now() + 1296000000,
      permissions: { 'tenant:1001': permissions },
    },
  })
}

test('租户总览用卡片展示关键指标、租户信息与快捷入口', async ({ page }) => {
  await seedSession(page, ['iam:overview:read', 'iam:member:read', 'iam:role:read'])
  await page.goto('/workspace')
  await expect(page).toHaveTitle('租户总览 · Jade Scaffold')
  await expect(page.getByRole('main', { name: '租户总览', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: '测试租户', exact: true })).toBeVisible()
  await expect(
    page.getByRole('region', { name: '测试租户' }).getByText('test-tenant', { exact: true }),
  ).toBeVisible()
  await expect(page.getByText('已运行 1 天 1 小时')).toBeVisible()

  const metrics = page.locator('.metric-card')
  await expect(metrics).toHaveCount(4)
  await expect(metrics.nth(0)).toContainText('成员')
  await expect(metrics.nth(0)).toContainText('12')
  await expect(metrics.nth(0)).toContainText('启用 9')
  await expect(metrics.nth(1)).toContainText('角色')
  await expect(metrics.nth(1)).toContainText('系统 1')
  await expect(metrics.nth(2)).toContainText('可用权限')
  await expect(metrics.nth(2)).toContainText('已授予 15 项')
  await expect(metrics.nth(3)).toContainText('角色分配')
  await expect(metrics.nth(3)).toContainText('7')

  await expect(page.getByRole('heading', { name: '租户信息', exact: true })).toBeVisible()
  await expect(page.getByText('1001', { exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: '快捷入口', exact: true })).toBeVisible()
  const quickLinks = page.getByRole('navigation', { name: '租户快捷入口' }).getByRole('link')
  await expect(quickLinks).toHaveCount(2)
  await expect(quickLinks.nth(0)).toHaveAccessibleName(/成员管理/)
  await expect(quickLinks.nth(1)).toHaveAccessibleName(/角色管理/)

  await page.getByRole('button', { name: '刷新', exact: true }).click()
  await expect(messageToast(page, '租户总览已刷新。')).toBeVisible()
  await expect(page.getByRole('heading', { name: '测试租户', exact: true })).toBeVisible()
})

test('租户总览加载失败可重试恢复', async ({ page }) => {
  await seedSession(page, ['iam:overview:read'])
  let attempts = 0
  await page.route(/\/api\/v1\/tenant\/overview(?:\?.*)?$/, (route) => {
    attempts += 1
    if (attempts === 1) {
      return route.fulfill({
        status: 403,
        json: {
          code: 'AUTH.PERMISSION_DENIED',
          message: 'forbidden',
          data: null,
          request_id: 'overview-denied',
        },
      })
    }
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data: tenantOverviewFixture,
        request_id: 'overview-retry',
      },
    })
  })
  await page.goto('/workspace')
  await expect(page.getByText('租户总览加载失败', { exact: true })).toBeVisible()
  await expect(page.getByText(/没有查看租户总览的权限/)).toBeVisible()
  await page.getByRole('button', { name: '重试', exact: true }).click()
  await expect(page.getByRole('heading', { name: '测试租户', exact: true })).toBeVisible()
  await expect(page.locator('.metric-card')).toHaveCount(4)
})

test('租户总览在常用断点下保持卡片布局且无横向溢出', async ({ page }) => {
  await seedSession(page, ['iam:overview:read', 'iam:member:read', 'iam:role:read'])
  for (const [width, height] of [
    [375, 812],
    [768, 900],
    [1024, 900],
    [1440, 1000],
    [1920, 1080],
    [812, 375],
  ]) {
    await page.setViewportSize({ width: width!, height: height! })
    await page.goto('/workspace')
    await expect(page.locator('.metric-card')).toHaveCount(4)
    const fillsContentWidth = await page.evaluate(() => {
      const main = document.getElementById('main-content')
      const overview = document.querySelector<HTMLElement>('.tenant-overview')
      if (!main || !overview) return false
      const style = getComputedStyle(main)
      const contentWidth =
        main.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
      return Math.abs(overview.getBoundingClientRect().width - contentWidth) <= 1
    })
    expect(fillsContentWidth).toBe(true)
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  }
})
