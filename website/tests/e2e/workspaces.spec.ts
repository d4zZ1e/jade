import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'
import { installTenantListMock, installTenantOverviewMock, installUserListMock } from './fixtures'

const authSessionKey = 'jade-scaffold:auth:v1'
const workspaceUser = { id: '9007199254740993', name: 'Jade' }
const platformWorkspace = { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' }
const tenantWorkspace = {
  id: 'tenant:1001',
  scope: 'TENANT',
  tenantId: '1001',
  name: '测试租户',
}
const sessionWith = (overrides: Record<string, unknown>) => ({
  user: workspaceUser,
  workspaces: [platformWorkspace, tenantWorkspace],
  defaultWorkspaceId: 'tenant:1001',
  selectedWorkspaceId: 'platform',
  accessToken: 'e2e-access',
  refreshToken: 'e2e-refresh',
  accessExpiresAt: Date.now() + 86400000,
  refreshExpiresAt: Date.now() + 1296000000,
  ...overrides,
})
const seedSession = async (page: Page, session: Record<string, unknown>) => {
  await page.addInitScript(({ key, value }) => sessionStorage.setItem(key, JSON.stringify(value)), {
    key: authSessionKey,
    value: session,
  })
}
const openNavigationIfMobile = async (page: Page) => {
  if ((page.viewportSize()?.width ?? 1440) < 768)
    await page.getByRole('button', { name: '打开导航' }).click()
}

test.beforeEach(async ({ page }) => {
  await installTenantListMock(page)
  await installTenantOverviewMock(page)
  await installUserListMock(page)
})

test('多个工作空间未选择时直达工作台进入选择页，选择后返回原目标', async ({ page }) => {
  await seedSession(page, sessionWith({ selectedWorkspaceId: null }))
  await page.goto('/users?page=2')
  await expect(page).toHaveURL((url) => url.pathname === '/workspaces')
  expect(new URL(page.url()).searchParams.get('redirect')).toBe('/users?page=2')
  await expect(page.locator('.login-card')).toBeVisible()
  await expect(page.locator('.login-intro')).toBeVisible()
  await expect(page.locator('.login-form-panel')).toBeVisible()
  await expect(page.locator('.login-form-panel input')).toHaveCount(0)
  await expect(page.getByRole('heading', { name: '选择工作空间', exact: true })).toBeVisible()
  const platformOption = page.getByRole('button', {
    name: '进入工作空间：平台管理中心（平台工作空间）',
    exact: true,
  })
  await expect(platformOption).toBeVisible()
  const optionBox = await platformOption.boundingBox()
  expect(optionBox!.height).toBeGreaterThanOrEqual(64)
  await platformOption.click()
  await expect(page).toHaveURL('/users?page=2')
  await expect(page.getByRole('main', { name: '用户管理', exact: true })).toBeVisible()
  await openNavigationIfMobile(page)
  await expect(
    page.getByRole('button', { name: '切换工作空间，当前：平台管理中心', exact: true }),
  ).toBeVisible()
})

test('无工作空间账号进入选择页显示空状态并可退出', async ({ page }) => {
  await seedSession(
    page,
    sessionWith({
      workspaces: [],
      defaultWorkspaceId: null,
      selectedWorkspaceId: null,
    }),
  )
  await page.goto('/tenants')
  await expect(page).toHaveURL((url) => url.pathname === '/workspaces')
  await expect(page.getByText('暂无可访问的工作空间', { exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: /^进入工作空间：/ })).toHaveCount(0)
  await page.getByRole('button', { name: '退出登录', exact: true }).click()
  await expect(page).toHaveURL('/login')
  expect(await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey)).toBe(null)
})

test('租户工作空间只展示租户菜单，访问平台页面回到租户总览', async ({ page }) => {
  await seedSession(page, sessionWith({ selectedWorkspaceId: 'tenant:1001' }))
  await page.goto('/workspace')
  await expect(page.getByRole('main', { name: '租户总览', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: '测试租户', exact: true })).toBeVisible()
  await openNavigationIfMobile(page)
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(3)
  await expect(navigation.getByRole('link', { name: '租户总览', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '成员管理', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '角色管理', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '租户管理', exact: true })).toHaveCount(0)
  await expect(navigation.getByRole('link', { name: '用户管理', exact: true })).toHaveCount(0)
  await page.goto('/users')
  await expect(page).toHaveURL('/workspace')
  await page.goto('/missing')
  await expect(page.getByRole('link', { name: '返回工作空间', exact: true })).toBeVisible()
})
