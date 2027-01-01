import { expect, test } from './fixtures'
import type { Page } from '@playwright/test'

const authSessionKey = 'jade-scaffold:auth:v1'
const sessionWith = (overrides: Record<string, unknown>) => ({
  user: { id: '9007199254740993', name: 'Jade' },
  workspaces: [
    { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' },
    { id: 'tenant:1001', scope: 'TENANT', tenantId: '1001', name: '测试租户' },
  ],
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

test('平台空间按权限码展示菜单并拦截未授权地址', async ({ page }) => {
  await seedSession(page, sessionWith({ permissions: { platform: ['platform:user:read'] } }))
  await page.goto('/tenants')
  await expect(page).toHaveURL('/users')
  await expect(page.getByRole('main', { name: '用户管理', exact: true })).toBeVisible()
  await openNavigationIfMobile(page)
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(1)
  await expect(navigation.getByRole('link', { name: '用户管理', exact: true })).toBeVisible()
  await page.goto('/roles')
  await expect(page).toHaveURL('/users')
})

test('平台空间无可访问菜单时进入无访问权限页', async ({ page }) => {
  await seedSession(page, sessionWith({ permissions: { platform: [] } }))
  await page.goto('/tenants')
  await expect(page).toHaveURL('/forbidden')
  await expect(page).toHaveTitle('无访问权限 · Jade Scaffold')
  await expect(page.getByRole('heading', { name: '当前账号没有访问该页面的权限' })).toBeVisible()
  await expect(page.getByRole('link', { name: '返回租户管理' })).toHaveCount(0)
  await openNavigationIfMobile(page)
  await expect(page.getByRole('navigation', { name: '主导航' }).getByRole('link')).toHaveCount(0)
})

test('租户空间空权限集合进入无访问权限页', async ({ page }) => {
  await seedSession(
    page,
    sessionWith({
      selectedWorkspaceId: 'tenant:1001',
      permissions: { 'tenant:1001': [] },
    }),
  )
  await page.goto('/workspace')
  await expect(page).toHaveURL('/forbidden')
  await expect(page.getByRole('heading', { name: '当前账号没有访问该页面的权限' })).toBeVisible()
  await openNavigationIfMobile(page)
  await expect(page.getByRole('navigation', { name: '主导航' }).getByRole('link')).toHaveCount(0)
})

test('租户空间按总览读取权限展示租户总览并拒绝平台地址', async ({ page }) => {
  await seedSession(
    page,
    sessionWith({
      selectedWorkspaceId: 'tenant:1001',
      permissions: { 'tenant:1001': ['iam:overview:read'] },
    }),
  )
  await page.goto('/workspace')
  await expect(page).toHaveURL('/workspace')
  await expect(page.getByRole('main', { name: '租户总览', exact: true })).toBeVisible()
  await openNavigationIfMobile(page)
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(1)
  await expect(navigation.getByRole('link', { name: '租户总览', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '成员管理', exact: true })).toHaveCount(0)
  await page.goto('/tenants')
  await expect(page).toHaveURL('/workspace')
  await page.goto('/members')
  await expect(page).toHaveURL('/workspace')
})

test('仅有成员读取权限时租户首页进入成员管理', async ({ page }) => {
  await seedSession(
    page,
    sessionWith({
      selectedWorkspaceId: 'tenant:1001',
      permissions: { 'tenant:1001': ['iam:member:read'] },
    }),
  )
  await page.goto('/workspace')
  await expect(page).toHaveURL('/members')
  await expect(page.getByRole('main', { name: '成员管理', exact: true })).toBeVisible()
})

test('租户空间按成员读取权限展示成员管理并拦截未授权地址', async ({ page }) => {
  await seedSession(
    page,
    sessionWith({
      selectedWorkspaceId: 'tenant:1001',
      permissions: { 'tenant:1001': ['iam:overview:read', 'iam:member:read'] },
    }),
  )
  await page.goto('/workspace')
  await openNavigationIfMobile(page)
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(2)
  await expect(navigation.getByRole('link', { name: '成员管理', exact: true })).toBeVisible()
  await page.goto('/members')
  await expect(page).toHaveURL('/members')
  await expect(page.getByRole('main', { name: '成员管理', exact: true })).toBeVisible()
})

test('租户空间按角色读取权限展示角色管理并拦截未授权地址', async ({ page }) => {
  await seedSession(
    page,
    sessionWith({
      selectedWorkspaceId: 'tenant:1001',
      permissions: { 'tenant:1001': ['iam:overview:read', 'iam:role:read'] },
    }),
  )
  await page.goto('/workspace')
  await openNavigationIfMobile(page)
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(2)
  await expect(navigation.getByRole('link', { name: '角色管理', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '成员管理', exact: true })).toHaveCount(0)
  await page.goto('/tenant-roles')
  await expect(page).toHaveURL('/tenant-roles')
  await expect(page.getByRole('main', { name: '角色管理', exact: true })).toBeVisible()
})
