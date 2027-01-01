import { expect, test } from './fixtures'
import { expectNoAutoFocus, navigateTo } from './helpers'

test('根地址和刷新进入租户管理并保留用户管理与角色管理导航', async ({ page }) => {
  await page.goto('/')
  await expect(page).toHaveURL('/tenants')
  await expect(page).toHaveTitle('租户管理 · Jade Scaffold')
  await expect(page.getByRole('main', { name: '租户管理', exact: true })).toBeVisible()
  if ((page.viewportSize()?.width ?? 1440) < 768)
    await page.getByRole('button', { name: '打开导航' }).click()
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(3)
  await expect(navigation.getByRole('link').first()).toHaveClass(/control-ripple/)
  await expect(navigation.getByRole('link', { name: '租户管理', exact: true })).toHaveAttribute(
    'aria-current',
    'page',
  )
  await expect(navigation.getByRole('link', { name: '用户管理', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '角色管理', exact: true })).toBeVisible()
  await page.reload()
  await expect(page).toHaveURL('/tenants')
  await expect(page.getByRole('main', { name: '租户管理', exact: true })).toBeVisible()
})

test('工作空间选择器位于侧栏标题下方并可展开全部工作空间', async ({ page }) => {
  await page.goto('/tenants')
  const switcher = page.getByRole('button', {
    name: '切换工作空间，当前：平台管理中心',
    exact: true,
  })
  if ((page.viewportSize()?.width ?? 1440) < 768) {
    await page.getByRole('button', { name: '打开导航' }).click()
    const header = await page.locator('.n-drawer-header').boundingBox()
    const control = await switcher.boundingBox()
    expect(header).not.toBe(null)
    expect(control).not.toBe(null)
    expect(control!.y).toBeGreaterThanOrEqual(header!.y + header!.height)
  } else {
    const header = await page.locator('.sidebar-header').boundingBox()
    const control = await page.locator('.sidebar .workspace-switcher').boundingBox()
    const navigation = await page.locator('.sidebar .app-navigation').boundingBox()
    expect(header).not.toBe(null)
    expect(control).not.toBe(null)
    expect(navigation).not.toBe(null)
    expect(control!.y).toBeGreaterThanOrEqual(header!.y + header!.height)
    expect(control!.y + control!.height).toBeLessThanOrEqual(navigation!.y)
  }
  await expect(switcher).toBeVisible()
  await switcher.click()
  await expect(page.getByRole('menuitem', { name: /测试租户/ })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: /平台管理中心/ })).toBeVisible()
})

for (const path of ['/examples', '/settings', '/unknown-page']) {
  test(`已移除或未知地址 ${path} 显示 404 并返回租户管理`, async ({ page }) => {
    await page.goto(path)
    await expect(page).toHaveTitle('页面不存在 · Jade Scaffold')
    await expect(page.getByRole('heading', { name: '这一页暂时没有找到' })).toBeVisible()
    await page.getByRole('link', { name: '返回租户管理', exact: true }).click()
    await expect(page).toHaveURL('/tenants')
  })
}

test('各断点的工作台与导航保持可用', async ({ page }) => {
  for (const [width, height] of [
    [375, 812],
    [768, 900],
    [1024, 900],
    [1440, 1000],
    [1920, 1080],
    [812, 375],
  ]) {
    await page.setViewportSize({ width: width!, height: height! })
    await page.goto('/tenants')
    await expect(page.getByRole('main', { name: '租户管理', exact: true })).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
    if (width! < 768) {
      await page.getByRole('button', { name: '打开导航' }).click()
      await expect(page.getByRole('navigation', { name: '主导航' }).getByRole('link')).toHaveCount(
        3,
      )
      await page.keyboard.press('Escape')
    }
  }
})

test('工作台 Header 保留租户面包屑与全局设置入口', async ({ page }) => {
  await page.goto('/tenants')
  const topbar = page.getByRole('banner')
  await expect(topbar.getByRole('navigation', { name: '面包屑' })).toContainText('租户管理')
  await expect(topbar.getByRole('textbox', { name: '全局搜索（暂未开放）' })).toBeVisible()
  const searchRadii = await page.evaluate(() => {
    const read = (selector: string) => {
      const element = document.querySelector(selector)
      return element ? getComputedStyle(element).borderTopLeftRadius : ''
    }
    return {
      wrapper: read('.topbar-search'),
      input: read('.topbar-search .n-input'),
      control: read('.topbar-actions .header-action'),
    }
  })
  expect(searchRadii).toEqual({ wrapper: '8px', input: '8px', control: '8px' })
  await topbar.getByRole('button', { name: '设置', exact: true }).click()
  await expect(page.locator('.settings-drawer')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(topbar.getByRole('button', { name: '设置', exact: true })).toBeFocused()
  await expect(page).toHaveURL('/tenants')
})

test('键盘跳转主内容和导航后焦点恢复', async ({ page }) => {
  await page.goto('/missing')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('link', { name: '跳转到主内容' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('main')).toBeFocused()
  if ((page.viewportSize()?.width ?? 1440) < 768) {
    const trigger = page.getByRole('button', { name: '打开导航' })
    await trigger.focus()
    await page.keyboard.press('Enter')
    const drawer = page
      .locator('.n-drawer')
      .filter({ has: page.getByRole('button', { name: '关闭导航' }) })
    await expect(drawer).toBeVisible()
    await expectNoAutoFocus(drawer)
    await expect(trigger).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(trigger).toBeFocused()
  }
  await navigateTo(page, '租户管理')
  await expect(page).toHaveURL('/tenants')
  await expect(page.getByRole('main')).toBeFocused()
})

test('侧栏折叠后导航链接保留名称并记住状态', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name === 'mobile', '侧栏折叠仅用于桌面与平板')
  await page.goto('/tenants')
  const sidebar = page.locator('.sidebar')
  await expect(sidebar.getByRole('link')).toHaveCount(3)
  await page.getByRole('button', { name: '收起侧边栏' }).click()
  const tenant = sidebar.getByRole('link', { name: '租户管理', exact: true })
  await expect(sidebar.locator('.nav-label')).toHaveCount(0)
  await expect(
    sidebar.getByRole('button', { name: '切换工作空间，当前：平台管理中心', exact: true }),
  ).toBeVisible()
  await tenant.hover()
  await expect(page.locator('.n-tooltip').filter({ hasText: '租户管理' })).toBeVisible()
  await page.reload()
  await expect(page.getByRole('button', { name: '展开侧边栏' })).toBeVisible()
  await page.getByRole('button', { name: '展开侧边栏' }).click()
  await expect(sidebar.locator('.nav-label')).toHaveCount(3)
})

test('长租户列表使用工作台独立滚动，顶栏保持固定', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 500 })
  await page.route('**/api/v1/tenants?**', (route) =>
    route.fulfill({
      json: {
        code: 200,
        message: 'success',
        request_id: 'scroll-test',
        data: Array.from({ length: 20 }, (_, i) => ({
          id: String(i + 1),
          code: `test-${i}`,
          name: `租户 ${i}`,
          status: 'active',
          created_at: '2026-12-31T00:00:00Z',
          updated_at: '2026-12-31T00:00:00Z',
        })),
        pagination: { page: 1, page_size: 20, total: 20, total_pages: 1, has_next: false },
      },
    }),
  )
  await page.goto('/tenants')
  await expect(page.getByRole('row')).toHaveCount(21)
  const content = page.locator('.workspace-scroll > .n-scrollbar-container')
  const before = await page.getByRole('banner').boundingBox()
  await content.evaluate((element) => {
    element.scrollTop = element.scrollHeight
  })
  await expect.poll(() => content.evaluate((element) => element.scrollTop)).toBeGreaterThan(0)
  const after = await page.getByRole('banner').boundingBox()
  expect(after?.y).toBe(before?.y)
  expect(await page.evaluate(() => window.scrollY)).toBe(0)
})
