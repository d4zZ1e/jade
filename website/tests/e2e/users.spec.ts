import type { Page } from '@playwright/test'
import { test, expect } from './fixtures'
import { expectNoAutoFocus, messageToast, navigateTo } from './helpers'
import type { User } from '../../src/types/user'

const installUsers = async (page: Page, count = 2) => {
  const state = {
    users: Array.from({ length: count }, (_, i): User => ({
      id: String(2001 + i),
      username: `user-${String(i + 1).padStart(2, '0')}`,
      email: `user${String(i + 1).padStart(2, '0')}@example.com`,
      display_name: i % 2 === 0 ? `测试用户${String(i + 1).padStart(2, '0')}` : null,
      status: i % 2 ? 'disabled' : 'active',
      created_at: `2026-12-${String(i + 1).padStart(2, '0')}T00:00:00Z`,
      updated_at: '2026-12-31T00:00:00Z',
    })),
    writes: [] as { method: string; body: Record<string, unknown>; id?: string }[],
    listError: 0,
    detailError: 0,
    patchError: 0,
  }
  await page.route(/\/api\/v1\/users(?:\/[0-9]+)?(?:\?.*)?$/, async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const id = url.pathname.split('/')[4]
    const method = request.method()
    const fail = async (status: number, code: string) =>
      route.fulfill({
        status,
        json: { code, message: 'server detail', data: null, request_id: 'user-test-request' },
      })
    const reply = async (data: unknown, extra: Record<string, unknown> = {}) =>
      route.fulfill({
        json: { code: 200, message: 'success', data, request_id: 'user-test-request', ...extra },
      })
    if (method === 'GET' && !id) {
      if (state.listError) return fail(state.listError, 'AUTH.PERMISSION_DENIED')
      let items = state.users.filter(
        (item) => !url.searchParams.get('status') || item.status === url.searchParams.get('status'),
      )
      const sort = url.searchParams.get('sort') || 'id'
      const key = sort.replace(/^-/, '') as keyof User
      items = [...items].sort(
        (a, b) =>
          String(a[key] ?? '').localeCompare(String(b[key] ?? '')) *
          (sort.startsWith('-') ? -1 : 1),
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
      if (state.detailError) return fail(state.detailError, 'USER.NOT_FOUND')
      const user = state.users.find((item) => item.id === id)
      return user ? reply(user) : fail(404, 'USER.NOT_FOUND')
    }
    const body = request.postDataJSON() as Record<string, unknown>
    state.writes.push({ method, body, ...(id ? { id } : {}) })
    if (method === 'POST') {
      if (state.users.some((item) => item.username === body.username))
        return fail(409, 'USER.USERNAME_CONFLICT')
      if (state.users.some((item) => item.email === body.email))
        return fail(409, 'USER.EMAIL_CONFLICT')
      const user: User = {
        id: '9223372036854775807',
        username: String(body.username),
        email: String(body.email),
        display_name: body.display_name ? String(body.display_name) : null,
        status: 'active',
        created_at: '2026-12-31T12:00:00Z',
        updated_at: '2026-12-31T12:00:00Z',
      }
      state.users.push(user)
      return reply(user)
    }
    if (state.patchError) return fail(state.patchError, 'AUTH.PERMISSION_DENIED')
    const user = state.users.find((item) => item.id === id)
    if (!user) return fail(404, 'USER.NOT_FOUND')
    Object.assign(user, body)
    return reply(user)
  })
  return state
}
const openCreate = async (page: Page) => {
  await page.getByRole('button', { name: '创建用户', exact: true }).click()
  return page.getByRole('dialog', { name: '创建用户', exact: true })
}

test('用户导航、创建、编辑与启停完整闭环', async ({ page, isMobile }) => {
  const state = await installUsers(page)
  await page.goto('/tenants')
  await navigateTo(page, '用户管理')
  await expect(page).toHaveURL('/users')
  await expect(page).toHaveTitle('用户管理 · Jade Scaffold')
  await expect(page.getByRole('main', { name: '用户管理', exact: true })).toBeVisible()
  await expect(page.getByText('共 2 个用户')).toBeVisible()
  await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
  if (isMobile) {
    for (const control of [
      page.getByRole('button', { name: '创建用户', exact: true }),
      page.getByRole('button', { name: '编辑 user-01', exact: true }),
      page.getByRole('button', { name: '设置', exact: true }),
    ]) {
      const box = await control.boundingBox()
      expect(box!.height).toBeGreaterThanOrEqual(44)
      expect(box!.width).toBeGreaterThanOrEqual(44)
    }
  }
  const modal = await openCreate(page)
  await expectNoAutoFocus(modal)
  await modal.getByLabel('用户名', { exact: true }).fill(' New.User ')
  await modal.getByLabel('邮箱', { exact: true }).fill(' New.User@Example.COM ')
  await modal.getByLabel('显示名称', { exact: true }).fill(' 新用户 ')
  await modal.getByRole('button', { name: '创建用户', exact: true }).click()
  await expect(modal).toBeHidden()
  await expect(messageToast(page, '用户已创建')).toBeVisible()
  await expect(page.getByRole('cell', { name: '9223372036854775807', exact: true })).toBeVisible()
  expect(state.writes[0]).toEqual({
    method: 'POST',
    body: { username: 'new.user', email: 'new.user@example.com', display_name: '新用户' },
  })
  await page.getByRole('button', { name: '编辑 new.user', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑用户', exact: true })
  await expect(edit.getByLabel('用户名', { exact: true })).toBeDisabled()
  await expect(edit.getByLabel('用户名', { exact: true })).toHaveValue('new.user')
  await expectNoAutoFocus(edit)
  await edit.getByLabel('邮箱', { exact: true }).fill(' Edited@Example.COM ')
  await edit.getByLabel('显示名称', { exact: true }).fill('')
  await edit.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(edit).toBeHidden()
  await expect(messageToast(page, '用户信息已更新')).toBeVisible()
  expect(state.writes[1]).toEqual({
    method: 'PATCH',
    id: '9223372036854775807',
    body: { email: 'edited@example.com', display_name: null },
  })
  await page.getByRole('button', { name: '停用 new.user', exact: true }).click()
  const stop = page.getByRole('dialog', { name: '停用用户', exact: true })
  await expect(stop).toContainText('new.user')
  await stop.getByRole('button', { name: '取消', exact: true }).click()
  expect(state.writes).toHaveLength(2)
  await page.getByRole('button', { name: '停用 new.user', exact: true }).click()
  await stop.getByRole('button', { name: '确认停用', exact: true }).click()
  await expect(stop).toBeHidden()
  expect(state.writes[2]?.body).toEqual({ status: 'disabled' })
  await page.getByRole('button', { name: '启用 new.user', exact: true }).click()
  await page.getByRole('button', { name: '确认启用', exact: true }).click()
  await expect(page.getByRole('button', { name: '停用 new.user', exact: true })).toBeVisible()
  expect(state.writes[3]?.body).toEqual({ status: 'active' })
})

test('字段校验、用户名与邮箱冲突保留输入并可修正重试', async ({ page }) => {
  const state = await installUsers(page)
  await page.goto('/users')
  const modal = await openCreate(page)
  await modal.getByRole('button', { name: '创建用户', exact: true }).click()
  await expect(modal.getByLabel('请修正表单错误')).toBeFocused()
  expect(state.writes).toHaveLength(0)
  await modal.getByLabel('用户名', { exact: true }).fill('ab')
  await modal.getByLabel('邮箱', { exact: true }).fill('bad')
  await modal.getByLabel('显示名称', { exact: true }).fill('名'.repeat(101))
  await modal.getByRole('button', { name: '创建用户', exact: true }).click()
  await expect(modal.getByLabel('请修正表单错误')).toBeFocused()
  await modal.getByLabel('用户名', { exact: true }).fill('user-01')
  await modal.getByLabel('邮箱', { exact: true }).fill('fresh@example.com')
  await modal.getByLabel('显示名称', { exact: true }).fill('保留这个名称')
  await modal.getByRole('button', { name: '创建用户', exact: true }).click()
  await expect(modal.getByText('该用户名已存在，请使用其他用户名。')).toBeVisible()
  await expect(modal.getByLabel('用户名', { exact: true })).toBeFocused()
  await expect(modal.getByLabel('显示名称', { exact: true })).toHaveValue('保留这个名称')
  await modal.getByLabel('用户名', { exact: true }).fill('fresh.user')
  await modal.getByLabel('邮箱', { exact: true }).fill('user01@example.com')
  await modal.getByRole('button', { name: '创建用户', exact: true }).click()
  await expect(modal.getByText('该邮箱已被其他用户使用，请更换邮箱。')).toBeVisible()
  await expect(modal.getByLabel('邮箱', { exact: true })).toBeFocused()
  await expect(modal.getByLabel('用户名', { exact: true })).toHaveValue('fresh.user')
  await modal.getByLabel('邮箱', { exact: true }).fill('fresh@example.com')
  await modal.getByRole('button', { name: '创建用户', exact: true }).click()
  await expect(modal).toBeHidden()
  expect(state.writes).toHaveLength(3)
})

test('服务端分页、每页数量、状态筛选与筛选内启停', async ({ page }) => {
  const state = await installUsers(page, 23)
  const queries: URL[] = []
  page.on('request', (request) => {
    if (request.method() === 'GET' && /\/users\?/.test(request.url()))
      queries.push(new URL(request.url()))
  })
  await page.goto('/users')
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
  await expect(page.getByText('共 12 个用户')).toBeVisible()
  const stopButton = page.getByRole('button', { name: /^停用 user-/ }).first()
  const username = (await stopButton.getAttribute('aria-label'))!.replace('停用 ', '')
  await stopButton.click()
  await page.getByRole('button', { name: '确认停用' }).click()
  await expect(page.getByText('共 11 个用户')).toBeVisible()
  await expect(page.getByRole('button', { name: `停用 ${username}`, exact: true })).toHaveCount(0)
  expect(state.writes.at(-1)?.body).toEqual({ status: 'disabled' })
})

test('列表权限错误、重试与空状态明确区分', async ({ page }) => {
  const state = await installUsers(page, 0)
  state.listError = 403
  await page.goto('/users')
  await expect(page.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(page.getByText('暂无用户', { exact: true })).toHaveCount(0)
  state.listError = 0
  await page.getByRole('button', { name: '重试', exact: true }).click()
  await expect(messageToast(page, '用户列表已刷新。')).toBeVisible()
  await expect(page.getByText('暂无用户', { exact: true })).toBeVisible()
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已停用', { exact: true }).click()
  await expect(page.getByText('当前状态下暂无用户')).toBeVisible()
})

test('详情与更新失败保留上下文且可重试', async ({ page }) => {
  const state = await installUsers(page)
  state.detailError = 404
  await page.goto('/users')
  await page.getByRole('button', { name: '编辑 user-01', exact: true }).click()
  const modal = page.getByRole('dialog', { name: '编辑用户', exact: true })
  await expect(modal.getByRole('alert')).toContainText('不存在或已不可访问')
  state.detailError = 0
  await modal.getByRole('button', { name: '重试详情' }).click()
  await expect(modal.getByLabel('邮箱', { exact: true })).toHaveValue('user01@example.com')
  await modal.getByLabel('邮箱', { exact: true }).fill('retry@example.com')
  state.patchError = 403
  await modal.getByRole('button', { name: '保存修改' }).click()
  await expect(modal.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(modal.getByLabel('邮箱', { exact: true })).toHaveValue('retry@example.com')
  state.patchError = 0
  await modal.getByRole('button', { name: '保存修改' }).click()
  await expect(modal).toBeHidden()
})

test('键盘打开关闭弹窗并恢复焦点', async ({ page }) => {
  await installUsers(page)
  await page.goto('/users')
  const trigger = page.getByRole('main').getByRole('button', { name: '创建用户', exact: true })
  await trigger.focus()
  await page.keyboard.press('Enter')
  const modal = page.getByRole('dialog', { name: '创建用户', exact: true })
  await expect(modal).toBeVisible()
  await expectNoAutoFocus(modal)
  await expect(trigger).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await expect(trigger).toBeFocused()
})

test('各视口、浅深主题和减少动态效果下保持租户页双卡片布局且无页面溢出', async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== 'desktop', '统一在桌面项目覆盖完整视口矩阵')
  await installUsers(page)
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
    await page.goto('/users')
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
      await expect(page.getByRole('main', { name: '用户管理', exact: true })).toBeVisible()
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      )
      await expect(page.locator('.user-heading, .page-heading')).toHaveCount(0)
      await expect(page.getByRole('row')).toHaveCount(3)
      await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
      const layout = await page.evaluate(() => {
        const main = document.querySelector('main')!
        const workspace = document.querySelector('.workspace')!.getBoundingClientRect()
        const mainRect = main.getBoundingClientRect()
        const filter = document
          .getElementById('users-filter-title')!
          .closest('section')!
          .getBoundingClientRect()
        const list = document
          .getElementById('users-list-title')!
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
          rowHeight: document.querySelector('.user-table tbody tr')!.getBoundingClientRect().height,
          paginationGap:
            document.querySelector('.user-pagination')!.getBoundingClientRect().top -
            document.querySelector('.user-table')!.getBoundingClientRect().bottom,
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
      const modal = await openCreate(page)
      await expect(modal.getByLabel('邮箱', { exact: true })).toBeVisible()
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
  await expect(modal.getByLabel('邮箱', { exact: true })).toBeVisible()
  await modal.getByRole('button', { name: '取消', exact: true }).click()
  expect(runtimeErrors).toEqual([])
})
