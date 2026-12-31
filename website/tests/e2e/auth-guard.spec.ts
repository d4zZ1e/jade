import { expect, test } from '@playwright/test'
import { installAuthenticatedSession, installTenantListMock } from './fixtures'

test.beforeEach(async ({ page }) => {
  await installTenantListMock(page)
})

const key = 'jade-scaffold:auth:v1'
const access = { token_type: 'Bearer', access_token: 'new-access', expires_in: 86400 }
const workspaceUser = { id: '9007199254740993', name: 'jade' }
const platformWorkspace = { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' }
const tenantWorkspace = {
  id: 'tenant:1001',
  scope: 'TENANT',
  tenantId: '1001',
  name: '测试租户',
}
const workspaceContext = {
  user: workspaceUser,
  workspaces: [platformWorkspace, tenantWorkspace],
  defaultWorkspaceId: 'tenant:1001',
}
const loginWorkspaceContext = {
  user: workspaceUser,
  workspaces: [platformWorkspace],
  defaultWorkspaceId: 'platform',
}
const loginData = {
  ...access,
  refresh_token: 'test-refresh',
  refresh_expires_in: 1296000,
  ...loginWorkspaceContext,
}
const envelope = (data: unknown) => ({
  code: 200,
  message: 'success',
  data,
  request_id: 'test-request',
})
const signIn = async (page: import('@playwright/test').Page) => {
  await page.getByLabel('用户名', { exact: true }).fill('jade')
  await page.getByLabel('密码', { exact: true }).fill('local-test')
  await page.getByRole('button', { name: '登录', exact: true }).click()
}

test('未登录直达及刷新保留目标，成功后返回原页的查询与锚点', async ({ page }) => {
  const target = '/tenants?tab=theme#palette'
  await page.addInitScript(() => {
    new MutationObserver(() => {
      if (document.querySelector('.app-shell'))
        document.documentElement.dataset.sawWorkspace = 'true'
    }).observe(document, { childList: true, subtree: true })
  })
  await page.route('**/api/v1/auth/login', (route) => route.fulfill({ json: envelope(loginData) }))
  await page.goto(target)
  await expect(page).toHaveURL((url) => url.pathname === '/login')
  expect(new URL(page.url()).searchParams.get('redirect')).toBe(target)
  await expect(page.locator('.app-shell')).toHaveCount(0)
  expect(await page.locator('html').getAttribute('data-saw-workspace')).toBe(null)
  await page.reload()
  expect(new URL(page.url()).searchParams.get('redirect')).toBe(target)
  await signIn(page)
  await expect(page).toHaveURL(target)
  await expect(page.getByRole('main', { name: '租户管理', exact: true })).toBeVisible()
  await page.reload()
  await expect(page).toHaveURL(target)
})

test('已登录访问登录页跳首页，不使用登录页的返回参数', async ({ page }) => {
  await installAuthenticatedSession(page)
  await page.goto('/login?redirect=/tenants')
  await expect(page).toHaveURL('/tenants')
  await expect(page.locator('.login-card')).toHaveCount(0)
  await expect(page.locator('.app-shell')).toBeVisible()
})

test('导航前自动刷新 Access Token，不闪现登录页', async ({ page }) => {
  await page.addInitScript((context) => {
    sessionStorage.setItem(
      'jade-scaffold:auth:v1',
      JSON.stringify({
        ...context,
        selectedWorkspaceId: 'platform',
        accessToken: 'expired-access',
        refreshToken: 'test-refresh',
        accessExpiresAt: Date.now() - 1000,
        refreshExpiresAt: Date.now() + 86400000,
      }),
    )
  }, workspaceContext)
  let refreshes = 0
  await page.route('**/api/v1/auth/refresh', (route) => {
    refreshes += 1
    return route.fulfill({ json: envelope(access) })
  })
  await page.goto('/tenants')
  await expect(page).toHaveURL('/tenants')
  await expect(page.locator('.app-shell')).toBeVisible()
  expect(refreshes).toBe(1)
  const tokenUpdated = await page.evaluate(
    (storageKey) => JSON.parse(sessionStorage.getItem(storageKey)!).accessToken === 'new-access',
    key,
  )
  expect(tokenUpdated).toBe(true)
})

test('导航刷新失败时清除会话，登录页保留原页面', async ({ page }) => {
  await page.addInitScript((context) => {
    sessionStorage.setItem(
      'jade-scaffold:auth:v1',
      JSON.stringify({
        ...context,
        selectedWorkspaceId: 'platform',
        accessToken: 'expired-access',
        refreshToken: 'test-refresh',
        accessExpiresAt: Date.now() - 1000,
        refreshExpiresAt: Date.now() + 86400000,
      }),
    )
  }, workspaceContext)
  await page.route('**/api/v1/auth/refresh', (route) =>
    route.fulfill({
      status: 503,
      json: {
        code: 'COMMON.UNAVAILABLE',
        message: 'unavailable',
        data: null,
        request_id: 'test-request',
      },
    }),
  )
  await page.goto('/tenants?tab=theme')
  await expect(page).toHaveURL('/login?redirect=/tenants?tab=theme')
  expect(await page.evaluate((storageKey) => sessionStorage.getItem(storageKey), key)).toBe(null)
  await expect(page.locator('.app-shell')).toHaveCount(0)
})

for (const redirect of [
  'https://external.invalid/path',
  '//external.invalid/path',
  '/tenants/..//external.invalid/path',
  '/login?redirect=/tenants',
]) {
  test(`登录返回地址 ${redirect} 回退首页`, async ({ page }) => {
    await page.route('**/api/v1/auth/login', (route) =>
      route.fulfill({ json: envelope(loginData) }),
    )
    await page.goto(`/login?redirect=${encodeURIComponent(redirect)}`)
    await signIn(page)
    await expect(page).toHaveURL('/tenants')
  })
}

test('退出后浏览器后退仍受守卫保护，不恢复工作台', async ({ page }) => {
  await installAuthenticatedSession(page)
  await page.goto('/tenants?from=history')
  await page.goto('/tenants?from=logout')
  await page.getByRole('button', { name: '账户：Jade' }).click()
  await page.getByRole('menuitem', { name: '退出登录' }).click()
  await expect(page).toHaveURL('/login')
  await page.goBack()
  await expect(page).toHaveURL('/login?redirect=/tenants?from=history')
  await expect(page.locator('.app-shell')).toHaveCount(0)
  expect(await page.evaluate((storageKey) => sessionStorage.getItem(storageKey), key)).toBe(null)
})
