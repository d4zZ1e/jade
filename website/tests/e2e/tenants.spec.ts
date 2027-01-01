import type { Page } from '@playwright/test'
import { test, expect } from './fixtures'
import { expectNoAutoFocus, messageToast, navigateTo } from './helpers'
import type { Tenant } from '../../src/types/tenant'

const installTenants = async (page: Page, count = 2) => {
  const state = {
    tenants: Array.from({ length: count }, (_, i): Tenant => ({
      id: String(1001 + i),
      code: `acme-${String(i + 1).padStart(2, '0')}`,
      name: `测试租户${String(i + 1).padStart(2, '0')}`,
      status: i % 2 ? 'disabled' : 'active',
      created_at: `2026-12-${String(i + 1).padStart(2, '0')}T00:00:00Z`,
      updated_at: '2026-12-31T00:00:00Z',
    })),
    writes: [] as { method: string; body: Record<string, unknown>; id?: string }[],
    listError: 0,
    detailError: 0,
    patchError: 0,
    listDelayMs: 0,
  }
  await page.route(/\/api\/v1\/tenants(?:\/[0-9]+)?(?:\?.*)?$/, async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const id = url.pathname.split('/')[4]
    const method = request.method()
    const fail = async (status: number, code: string) =>
      route.fulfill({
        status,
        json: { code, message: 'server detail', data: null, request_id: 'tenant-test-request' },
      })
    const reply = async (data: unknown, extra: Record<string, unknown> = {}) =>
      route.fulfill({
        json: { code: 200, message: 'success', data, request_id: 'tenant-test-request', ...extra },
      })
    if (method === 'GET' && !id) {
      if (state.listError) return fail(state.listError, 'AUTH.PERMISSION_DENIED')
      if (state.listDelayMs) await new Promise((resolve) => setTimeout(resolve, state.listDelayMs))
      let items = state.tenants.filter(
        (item) => !url.searchParams.get('status') || item.status === url.searchParams.get('status'),
      )
      const sort = url.searchParams.get('sort') || 'id'
      const key = sort.replace(/^-/, '') as keyof Tenant
      items = [...items].sort(
        (a, b) => a[key].localeCompare(b[key]) * (sort.startsWith('-') ? -1 : 1),
      )
      const current = Number(url.searchParams.get('page') || 1)
      const size = Number(url.searchParams.get('page_size') || 20)
      const total = items.length
      return reply(items.slice((current - 1) * size, current * size), {
        pagination: {
          page: current,
          page_size: size,
          total,
          total_pages: Math.ceil(total / size),
          has_next: current * size < total,
        },
      })
    }
    if (method === 'GET') {
      if (state.detailError) return fail(state.detailError, 'TENANT.NOT_FOUND')
      return reply(state.tenants.find((item) => item.id === id))
    }
    const body = request.postDataJSON() as Record<string, unknown>
    state.writes.push({ method, body, ...(id ? { id } : {}) })
    if (method === 'POST') {
      if (state.tenants.some((item) => item.code === body.code))
        return fail(409, 'TENANT.CODE_CONFLICT')
      const tenant: Tenant = {
        id: '9223372036854775807',
        code: String(body.code),
        name: String(body.name),
        status: 'active',
        created_at: '2026-12-31T12:00:00Z',
        updated_at: '2026-12-31T12:00:00Z',
      }
      state.tenants.push(tenant)
      return reply(tenant)
    }
    if (state.patchError) return fail(state.patchError, 'AUTH.PERMISSION_DENIED')
    const tenant = state.tenants.find((item) => item.id === id)!
    Object.assign(tenant, body)
    return reply(tenant)
  })
  return state
}
const openCreate = async (page: Page) => {
  await page.getByRole('button', { name: '创建租户', exact: true }).click()
  return page.getByRole('dialog', { name: '创建租户', exact: true })
}

test('租户导航、创建、编辑与启停完整闭环', async ({ page, isMobile }) => {
  const state = await installTenants(page)
  await page.goto('/')
  await navigateTo(page, '租户管理')
  await expect(page).toHaveURL('/tenants')
  await expect(page).toHaveTitle('租户管理 · Jade Scaffold')
  await expect(page.getByText('共 2 个租户')).toBeVisible()
  await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
  await expect(page.getByRole('combobox', { name: '排序', exact: true })).toHaveCount(0)
  await expect(page.getByRole('combobox', { name: '每页数量' }).locator('..')).toHaveCSS(
    'height',
    isMobile ? '44px' : '32px',
  )
  if (isMobile) {
    for (const control of [
      page.getByRole('button', { name: '创建租户', exact: true }),
      page.getByRole('button', { name: '编辑 测试租户01', exact: true }),
      page.getByRole('button', { name: '设置', exact: true }),
    ]) {
      const box = await control.boundingBox()
      expect(box!.height).toBeGreaterThanOrEqual(44)
      expect(box!.width).toBeGreaterThanOrEqual(44)
    }
  }
  const modal = await openCreate(page)
  await modal.getByLabel('租户编码', { exact: true }).fill(' New.Team ')
  await modal.getByLabel('租户名称', { exact: true }).fill(' 新租户 ')
  await modal.getByRole('button', { name: '创建租户', exact: true }).click()
  await expect(modal).toBeHidden()
  await expect(messageToast(page, '租户已创建')).toBeVisible()
  await expect(page.getByRole('cell', { name: '9223372036854775807', exact: true })).toBeVisible()
  expect(state.writes[0]).toEqual({ method: 'POST', body: { code: 'new.team', name: '新租户' } })
  await page.getByRole('button', { name: '编辑 新租户', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑租户', exact: true })
  await expect(edit.getByLabel('租户编码', { exact: true })).toBeDisabled()
  await expect(edit.getByLabel('租户名称', { exact: true })).toHaveValue('新租户')
  await edit.getByLabel('租户名称', { exact: true }).fill('已编辑租户')
  await edit.getByRole('button', { name: '保存修改' }).click()
  await expect(edit).toBeHidden()
  expect(state.writes[1]?.body).toEqual({ name: '已编辑租户' })
  await page.getByRole('button', { name: '停用 已编辑租户', exact: true }).click()
  const stop = page.getByRole('dialog', { name: '停用租户', exact: true })
  await expect(stop).toContainText('已编辑租户')
  await stop.getByRole('button', { name: '取消', exact: true }).click()
  expect(state.writes).toHaveLength(2)
  await page.getByRole('button', { name: '停用 已编辑租户', exact: true }).click()
  await stop.getByRole('button', { name: '确认停用' }).click()
  await expect(stop).toBeHidden()
  expect(state.writes[2]?.body).toEqual({ status: 'disabled' })
  await page.getByRole('button', { name: '启用 已编辑租户', exact: true }).click()
  await page.getByRole('button', { name: '确认启用' }).click()
  await expect(page.getByRole('button', { name: '停用 已编辑租户', exact: true })).toBeVisible()
  expect(state.writes[3]?.body).toEqual({ status: 'active' })
})

test('字段校验、重复编码保留输入并可修正重试', async ({ page }) => {
  const state = await installTenants(page)
  await page.goto('/tenants')
  const modal = await openCreate(page)
  await modal.getByRole('button', { name: '创建租户', exact: true }).click()
  await expect(modal.getByLabel('请修正表单错误')).toBeFocused()
  expect(state.writes).toHaveLength(0)
  await modal.getByLabel('租户编码', { exact: true }).fill('acme-01')
  await modal.getByLabel('租户名称', { exact: true }).fill('保留这个名称')
  await modal.getByRole('button', { name: '创建租户', exact: true }).click()
  await expect(modal.getByText('该租户编码已存在，请使用其他编码。')).toBeVisible()
  await expect(modal.getByLabel('租户名称', { exact: true })).toHaveValue('保留这个名称')
  await expect(modal.getByLabel('租户编码', { exact: true })).toBeFocused()
  await modal.getByLabel('租户编码', { exact: true }).fill('unique-team')
  await modal.getByRole('button', { name: '创建租户', exact: true }).click()
  await expect(modal).toBeHidden()
})

test('服务端分页、每页数量、状态筛选与筛选内启停', async ({ page }) => {
  const state = await installTenants(page, 23)
  const queries: URL[] = []
  page.on('request', (request) => {
    if (request.method() === 'GET' && /\/tenants\?/.test(request.url()))
      queries.push(new URL(request.url()))
  })
  await page.goto('/tenants')
  await expect(page.getByRole('row')).toHaveCount(21)
  await page.getByRole('button', { name: '下一页' }).click()
  await expect(page.getByRole('row')).toHaveCount(4)
  await page.getByRole('combobox', { name: '每页数量' }).click()
  await page.getByRole('option', { name: '10 条 / 页', exact: true }).click()
  await expect(page.getByRole('row')).toHaveCount(11)
  expect(queries.at(-1)?.searchParams.get('page')).toBe('1')
  expect(queries.at(-1)?.searchParams.get('page_size')).toBe('10')
  expect(queries.at(-1)?.searchParams.get('sort')).toBe('-created_at')
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已启用', { exact: true }).click()
  await expect(page.getByText('共 12 个租户')).toBeVisible()
  await page.getByRole('button', { name: '停用 测试租户23', exact: true }).click()
  await page.getByRole('button', { name: '确认停用' }).click()
  await expect(page.getByText('共 11 个租户')).toBeVisible()
  await expect(page.getByRole('button', { name: '停用 测试租户23', exact: true })).toHaveCount(0)
  expect(state.writes.at(-1)?.body).toEqual({ status: 'disabled' })
})

test('列表权限错误、重试与空状态明确区分', async ({ page }) => {
  const state = await installTenants(page, 0)
  state.listError = 403
  await page.goto('/tenants')
  await expect(page.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(page.getByText('暂无租户', { exact: true })).toHaveCount(0)
  state.listError = 0
  await page.getByRole('button', { name: '重试', exact: true }).click()
  await expect(messageToast(page, '租户列表已刷新。')).toBeVisible()
  await expect(page.getByText('暂无租户', { exact: true })).toBeVisible()
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已停用', { exact: true }).click()
  await expect(page.getByText('当前状态下暂无租户')).toBeVisible()
})

test('详情与更新失败保留上下文且可重试', async ({ page }) => {
  const state = await installTenants(page)
  state.detailError = 404
  await page.goto('/tenants')
  await page.getByRole('button', { name: '编辑 测试租户01', exact: true }).click()
  const modal = page.getByRole('dialog', { name: '编辑租户', exact: true })
  await expect(modal.getByRole('alert')).toContainText('不存在或已不可访问')
  state.detailError = 0
  await modal.getByRole('button', { name: '重试详情' }).click()
  await modal.getByLabel('租户名称', { exact: true }).fill('重试名称')
  state.patchError = 403
  await modal.getByRole('button', { name: '保存修改' }).click()
  await expect(modal.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(modal.getByLabel('租户名称', { exact: true })).toHaveValue('重试名称')
  state.patchError = 0
  await modal.getByRole('button', { name: '保存修改' }).click()
  await expect(modal).toBeHidden()
})

test('键盘打开关闭弹窗并恢复焦点', async ({ page }) => {
  await installTenants(page)
  await page.goto('/tenants')
  const trigger = page.getByRole('main').getByRole('button', { name: '创建租户', exact: true })
  await trigger.focus()
  await page.keyboard.press('Enter')
  const modal = page.getByRole('dialog', { name: '创建租户', exact: true })
  await expect(modal).toBeVisible()
  await expectNoAutoFocus(modal)
  await expect(trigger).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await expect(trigger).toBeFocused()
})

test('快速响应不闪现列表加载骨架，慢响应超过延迟后才显示', async ({ page }) => {
  const state = await installTenants(page)
  await page.addInitScript(() => {
    const seen = { loading: false }
    ;(window as unknown as { __loadingSeen?: typeof seen }).__loadingSeen = seen
    new MutationObserver(() => {
      if (document.querySelector('.tenant-loading')) seen.loading = true
    }).observe(document.documentElement, { childList: true, subtree: true })
  })
  await page.goto('/tenants')
  const table = page.getByRole('region', { name: '租户列表，可横向滚动' })
  await expect(table).toBeVisible()
  await page.getByRole('button', { name: '刷新列表', exact: true }).click()
  await expect(messageToast(page, '租户列表已刷新。')).toBeVisible()
  await Promise.all([
    page.waitForResponse(
      (response) =>
        response.url().includes('/api/v1/tenants') && response.url().includes('status=disabled'),
    ),
    page.getByRole('radiogroup', { name: '状态' }).getByText('已停用', { exact: true }).click(),
  ])
  await expect(page.getByText('共 1 个租户')).toBeVisible()
  expect(
    await page.evaluate(
      () => (window as unknown as { __loadingSeen?: { loading: boolean } }).__loadingSeen?.loading,
    ),
  ).toBe(false)

  state.listDelayMs = 800
  const refreshResponse = page.waitForResponse((response) =>
    response.url().includes('/api/v1/tenants'),
  )
  await page.getByRole('button', { name: '刷新列表', exact: true }).click()
  await page.waitForTimeout(350)
  await expect(table).toBeVisible()
  await expect(page.locator('.tenant-loading')).toHaveCount(0)
  await refreshResponse
  await expect(table).toBeVisible()

  state.listDelayMs = 800
  const navigation = page.goto('/tenants')
  await expect(page.locator('.tenant-loading')).toBeVisible()
  await navigation
  await expect(table).toBeVisible()
  await expect(page.locator('.tenant-loading')).toHaveCount(0)
})

test('各视口、浅深主题和减少动态效果下无页面溢出', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== 'desktop', '统一在桌面项目覆盖完整视口矩阵')
  await installTenants(page)
  const runtimeErrors: string[] = []
  page.on('pageerror', (error) => runtimeErrors.push(error.message))
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const dark of [false, true]) {
    await page.addInitScript(
      (value) =>
        localStorage.setItem(
          'jade-scaffold:appearance:v1',
          JSON.stringify({ mode: value ? 'dark' : 'light' }),
        ),
      dark,
    )
    await page.goto('/tenants')
    await expect(page.locator('html')).toHaveAttribute('data-theme', dark ? 'dark' : 'light')
    for (const viewport of [
      { width: 375, height: 812 },
      { width: 768, height: 900 },
      { width: 1024, height: 900 },
      { width: 1440, height: 1000 },
      { width: 1920, height: 1080 },
      { width: 812, height: 375 },
    ]) {
      await page.setViewportSize(viewport)
      await expect(page.getByRole('main', { name: '租户管理', exact: true })).toBeVisible()
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      )
      await expect(page.locator('.tenant-heading, .page-heading')).toHaveCount(0)
      await expect(page.getByRole('row')).toHaveCount(3)
      await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
      const layout = await page.evaluate(() => {
        const main = document.querySelector('main')!
        const workspace = document.querySelector('.workspace')!.getBoundingClientRect()
        const mainRect = main.getBoundingClientRect()
        const filter = document
          .getElementById('tenants-filter-title')!
          .closest('section')!
          .getBoundingClientRect()
        const list = document
          .getElementById('tenants-list-title')!
          .closest('section')!
          .getBoundingClientRect()
        const style = getComputedStyle(main)
        return {
          widthGap: workspace.width - mainRect.width,
          filterInset: filter.left - mainRect.left,
          contentPadding: parseFloat(style.paddingLeft),
          cardGap: list.top - filter.bottom,
          cardWidthGap: filter.width - list.width,
          bottomGap: mainRect.bottom - list.bottom - parseFloat(style.paddingBottom),
          filterHeight: filter.height,
          fontSize: getComputedStyle(main).fontSize,
          rowHeight: document.querySelector('.tenant-table tbody tr')!.getBoundingClientRect()
            .height,
          paginationGap:
            document.querySelector('.tenant-pagination')!.getBoundingClientRect().top -
            document.querySelector('.tenant-table')!.getBoundingClientRect().bottom,
        }
      })
      expect(layout.widthGap).toBeCloseTo(0, 0)
      expect(layout.filterInset).toBeCloseTo(layout.contentPadding, 0)
      expect(layout.cardGap).toBeCloseTo(12, 0)
      expect(layout.cardWidthGap).toBeCloseTo(0, 0)
      expect(layout.bottomGap).toBeCloseTo(0, 0)
      expect(layout.fontSize).toBe('13px')
      expect(layout.paginationGap).toBeLessThanOrEqual(16)
      if (viewport.width >= 1024) {
        expect(layout.filterHeight).toBeLessThanOrEqual(64)
        expect(layout.rowHeight).toBeLessThanOrEqual(40)
      }
      if (viewport.width === 1440)
        await page.screenshot({
          path: testInfo.outputPath(dark ? 'compact-dark.png' : 'compact-light.png'),
        })
      const modal = await openCreate(page)
      await expect(modal.getByLabel('租户名称', { exact: true })).toBeVisible()
      const box = await modal.boundingBox()
      expect(box!.width).toBeLessThanOrEqual(viewport.width - 24)
      await modal.getByRole('button', { name: '取消', exact: true }).click()
      await expect(modal).toBeHidden()
    }
  }
  // 在 1440px 屏幕上，200% 浏览器缩放等效为 720px 的 CSS 布局视口。
  await page.setViewportSize({ width: 720, height: 500 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  const modal = await openCreate(page)
  await expect(modal.getByLabel('租户名称', { exact: true })).toBeVisible()
  await modal.getByRole('button', { name: '取消', exact: true }).click()
  expect(runtimeErrors).toEqual([])
})
