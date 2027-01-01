import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { navigateTo } from './helpers'
import type { Member, MemberStatus } from '../../src/types/member'

const authSessionKey = 'jade-scaffold:auth:v1'
const seedTenantSession = async (
  page: Page,
  permissions: string[] = ['iam:member:read', 'iam:member:write'],
) => {
  await page.addInitScript(({ key, value }) => sessionStorage.setItem(key, JSON.stringify(value)), {
    key: authSessionKey,
    value: {
      user: { id: '9007199254740993', name: 'Jade' },
      workspaces: [
        { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' },
        { id: 'tenant:1001', scope: 'TENANT', tenantId: '1001', name: '测试租户' },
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
const statusFor = (index: number, count: number): MemberStatus => {
  if (count === 23) return index < 12 ? 'active' : index < 18 ? 'disabled' : 'removed'
  return index % 2 ? 'disabled' : 'active'
}
const installMembers = async (page: Page, count = 2) => {
  const state = {
    members: Array.from({ length: count }, (_, index): Member => ({
      id: String(4001 + index),
      tenant_id: '1001',
      user_id: String(2001 + index),
      status: statusFor(index, count),
      created_at: `2026-12-${String(index + 1).padStart(2, '0')}T00:00:00Z`,
      updated_at: '2026-12-31T00:00:00Z',
    })),
    writes: [] as {
      method: string
      body?: Record<string, unknown>
      id?: string
      restores?: boolean
    }[],
    listError: 0,
    mutationError: 0,
  }
  await page.route(
    /\/api\/v1\/tenant\/members(?:\/[0-9]+(?:\/restore)?)?(?:\?.*)?$/,
    async (route) => {
      const request = route.request()
      const url = new URL(request.url())
      const segments = url.pathname.split('/').filter(Boolean)
      const id = segments[4]
      const restores = segments[5] === 'restore'
      const method = request.method()
      const fail = async (status: number, code: string) =>
        route.fulfill({
          status,
          json: { code, message: 'server detail', data: null, request_id: 'member-test-request' },
        })
      const reply = async (data: unknown, extra: Record<string, unknown> = {}) =>
        route.fulfill({
          json: {
            code: 200,
            message: 'success',
            data,
            request_id: 'member-test-request',
            ...extra,
          },
        })
      if (method === 'GET' && !id) {
        if (state.listError) return fail(state.listError, 'AUTH.PERMISSION_DENIED')
        let items = state.members.filter(
          (item) =>
            !url.searchParams.get('status') || item.status === url.searchParams.get('status'),
        )
        const sort = url.searchParams.get('sort') || 'id'
        const key = sort.replace(/^-/, '') as keyof Member
        items = [...items].sort(
          (left, right) =>
            String(left[key] ?? '').localeCompare(String(right[key] ?? '')) *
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
        const member = state.members.find((item) => item.id === id)
        return member ? reply(member) : fail(404, 'MEMBER.NOT_FOUND')
      }
      if (method === 'POST' && !id) {
        const body = request.postDataJSON() as Record<string, unknown>
        state.writes.push({ method, body })
        if (state.members.some((item) => item.user_id === body.user_id))
          return fail(409, 'MEMBER.ALREADY_EXISTS')
        if (body.user_id === '9999') return fail(404, 'MEMBER.USER_NOT_FOUND')
        const created: Member = {
          id: '9223372036854775807',
          tenant_id: '1001',
          user_id: String(body.user_id),
          status: 'active',
          created_at: '2027-01-01T12:00:00Z',
          updated_at: '2027-01-01T12:00:00Z',
        }
        state.members.push(created)
        return reply(created)
      }
      if (method === 'POST' && restores) {
        state.writes.push({ method, id, restores: true })
        if (state.mutationError) return fail(state.mutationError, 'AUTH.PERMISSION_DENIED')
        const member = state.members.find((item) => item.id === id)
        if (!member) return fail(404, 'MEMBER.NOT_FOUND')
        if (member.status !== 'removed') return fail(409, 'MEMBER.INVALID_TRANSITION')
        member.status = 'active'
        member.updated_at = '2027-01-01T13:00:00Z'
        return reply(member)
      }
      if (state.mutationError)
        return fail(
          state.mutationError,
          state.mutationError === 403 ? 'AUTH.PERMISSION_DENIED' : 'MEMBER.INVALID_TRANSITION',
        )
      const body = request.postDataJSON() as Record<string, unknown>
      state.writes.push({ method, body, id })
      const member = state.members.find((item) => item.id === id)
      if (!member) return fail(404, 'MEMBER.NOT_FOUND')
      if (member.status === 'removed' && body.status !== 'removed')
        return fail(409, 'MEMBER.INVALID_TRANSITION')
      Object.assign(member, body, { updated_at: '2027-01-01T13:00:00Z' })
      return reply(member)
    },
  )
  return state
}
const openCreate = async (page: Page) => {
  await page.getByRole('button', { name: '添加成员', exact: true }).click()
  return page.getByRole('dialog', { name: '添加成员', exact: true })
}

test('成员导航、添加、启停、移除与恢复完整闭环', async ({ page, isMobile }) => {
  const state = await installMembers(page)
  await seedTenantSession(page)
  await page.goto('/workspace')
  await navigateTo(page, '成员管理')
  await expect(page).toHaveURL('/members')
  await expect(page).toHaveTitle('成员管理 · Jade Scaffold')
  await expect(page.getByRole('main', { name: '成员管理', exact: true })).toBeVisible()
  await expect(page.getByText('共 2 个成员')).toBeVisible()
  await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
  if (isMobile) {
    for (const control of [
      page.getByRole('button', { name: '添加成员', exact: true }),
      page.getByRole('button', { name: '停用成员 2001', exact: true }),
      page.getByRole('button', { name: '设置', exact: true }),
    ]) {
      const box = await control.boundingBox()
      expect(box!.height).toBeGreaterThanOrEqual(43.9)
      expect(box!.width).toBeGreaterThanOrEqual(43.9)
    }
  }
  const modal = await openCreate(page)
  await expect(modal.getByLabel('用户 ID', { exact: true })).toBeFocused()
  await modal.getByLabel('用户 ID', { exact: true }).fill(' 2003 ')
  await modal.getByRole('button', { name: '添加成员', exact: true }).click()
  await expect(modal).toBeHidden()
  await expect(page.getByRole('status').filter({ hasText: '成员已添加' })).toBeVisible()
  await expect(page.getByRole('cell', { name: '2003', exact: true })).toBeVisible()
  expect(state.writes[0]).toEqual({ method: 'POST', body: { user_id: '2003' } })
  await page.getByRole('button', { name: '停用成员 2003', exact: true }).click()
  const stop = page.getByRole('dialog', { name: '停用成员', exact: true })
  await expect(stop).toContainText('用户 2003')
  await stop.getByRole('button', { name: '取消', exact: true }).click()
  expect(state.writes).toHaveLength(1)
  await page.getByRole('button', { name: '停用成员 2003', exact: true }).click()
  await stop.getByRole('button', { name: '确认停用', exact: true }).click()
  await expect(stop).toBeHidden()
  await page.getByRole('button', { name: '启用成员 2003', exact: true }).click()
  await page.getByRole('button', { name: '确认启用', exact: true }).click()
  await expect(page.getByRole('button', { name: '停用成员 2003', exact: true })).toBeVisible()
  await page.getByRole('button', { name: '移除成员 2003', exact: true }).click()
  await page.getByRole('button', { name: '确认移除', exact: true }).click()
  await expect(page.getByRole('cell', { name: '已移除', exact: true })).toBeVisible()
  await page.getByRole('button', { name: '恢复成员 2003', exact: true }).click()
  await page.getByRole('button', { name: '确认恢复', exact: true }).click()
  await expect(page.getByRole('button', { name: '停用成员 2003', exact: true })).toBeVisible()
  expect(state.writes.slice(1)).toEqual([
    { method: 'PATCH', id: '9223372036854775807', body: { status: 'disabled' } },
    { method: 'PATCH', id: '9223372036854775807', body: { status: 'active' } },
    { method: 'PATCH', id: '9223372036854775807', body: { status: 'removed' } },
    { method: 'POST', id: '9223372036854775807', restores: true },
  ])
})

test('用户 ID 校验、重复成员与用户不存在保留输入并可修正重试', async ({ page }) => {
  const state = await installMembers(page)
  await seedTenantSession(page)
  await page.goto('/members')
  const modal = await openCreate(page)
  await modal.getByRole('button', { name: '添加成员', exact: true }).click()
  await expect(modal.getByLabel('用户 ID', { exact: true })).toBeFocused()
  await expect(modal.getByText('请输入 1–19 位有效数字的用户 ID')).toBeVisible()
  expect(state.writes).toHaveLength(0)
  await modal.getByLabel('用户 ID', { exact: true }).fill('9223372036854775808')
  await modal.getByRole('button', { name: '添加成员', exact: true }).click()
  await expect(modal.getByText('不超过 9223372036854775807')).toBeVisible()
  expect(state.writes).toHaveLength(0)
  await modal.getByLabel('用户 ID', { exact: true }).fill('2001')
  await modal.getByRole('button', { name: '添加成员', exact: true }).click()
  await expect(modal.getByText('该用户已是当前租户成员，请勿重复添加。')).toBeVisible()
  await expect(modal.getByLabel('用户 ID', { exact: true })).toBeFocused()
  await expect(modal.getByLabel('用户 ID', { exact: true })).toHaveValue('2001')
  await modal.getByLabel('用户 ID', { exact: true }).fill('9999')
  await modal.getByRole('button', { name: '添加成员', exact: true }).click()
  await expect(modal.getByText('未找到该用户，请检查用户 ID 后重试。')).toBeVisible()
  await expect(modal.getByLabel('用户 ID', { exact: true })).toBeFocused()
  await modal.getByLabel('用户 ID', { exact: true }).fill('2004')
  await modal.getByRole('button', { name: '添加成员', exact: true }).click()
  await expect(modal).toBeHidden()
  expect(state.writes).toHaveLength(3)
})

test('服务端分页、每页数量、状态筛选与筛选内启停', async ({ page }) => {
  const state = await installMembers(page, 23)
  await seedTenantSession(page)
  const activeCount = state.members.filter((item) => item.status === 'active').length
  const removedCount = state.members.filter((item) => item.status === 'removed').length
  const queries: URL[] = []
  page.on('request', (request) => {
    if (request.method() === 'GET' && /\/tenant\/members\?/.test(request.url()))
      queries.push(new URL(request.url()))
  })
  await page.goto('/members')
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
  await expect(page.getByText(`共 ${activeCount} 个成员`)).toBeVisible()
  const stopButton = page.getByRole('button', { name: /^停用成员 / }).first()
  const userId = (await stopButton.getAttribute('aria-label'))!.replace('停用成员 ', '')
  await stopButton.click()
  await page.getByRole('button', { name: '确认停用' }).click()
  await expect(page.getByText(`共 ${activeCount - 1} 个成员`)).toBeVisible()
  await expect(page.getByRole('button', { name: `停用成员 ${userId}`, exact: true })).toHaveCount(0)
  expect(state.writes.at(-1)?.body).toEqual({ status: 'disabled' })
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已移除', { exact: true }).click()
  await expect(page.getByText(`共 ${removedCount} 个成员`)).toBeVisible()
  await expect(page.getByRole('button', { name: /^恢复成员 / }).first()).toBeVisible()
})

test('列表权限错误、重试与空状态明确区分', async ({ page }) => {
  const state = await installMembers(page, 0)
  state.listError = 403
  await seedTenantSession(page)
  await page.goto('/members')
  await expect(page.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(page.getByText('暂无成员', { exact: true })).toHaveCount(0)
  state.listError = 0
  await page.getByRole('button', { name: '重试', exact: true }).click()
  await expect(page.getByText('暂无成员', { exact: true })).toBeVisible()
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已停用', { exact: true }).click()
  await expect(page.getByText('当前状态下暂无成员')).toBeVisible()
})

test('成员操作失败保留确认弹窗和上下文，可重试', async ({ page }) => {
  const state = await installMembers(page)
  await seedTenantSession(page)
  await page.goto('/members')
  await page.getByRole('button', { name: '移除成员 2001', exact: true }).click()
  const dialog = page.getByRole('dialog', { name: '移除成员', exact: true })
  state.mutationError = 403
  await dialog.getByRole('button', { name: '确认移除', exact: true }).click()
  await expect(dialog.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(dialog).toBeVisible()
  state.mutationError = 0
  await dialog.getByRole('button', { name: '确认移除', exact: true }).click()
  await expect(dialog).toBeHidden()
  expect(state.writes.at(-1)?.body).toEqual({ status: 'removed' })
})

test('键盘打开关闭弹窗并恢复焦点', async ({ page }) => {
  await installMembers(page)
  await seedTenantSession(page)
  await page.goto('/members')
  const trigger = page.getByRole('button', { name: '添加成员', exact: true })
  await trigger.focus()
  await page.keyboard.press('Enter')
  const modal = page.getByRole('dialog', { name: '添加成员', exact: true })
  await expect(modal.getByLabel('用户 ID', { exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await expect(trigger).toBeFocused()
})

test('各视口、浅深主题和减少动态效果下保持成员页双卡片布局且无页面溢出', async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== 'desktop', '统一在桌面项目覆盖完整视口矩阵')
  await installMembers(page)
  await seedTenantSession(page)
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
    await page.goto('/members')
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
      await expect(page.getByRole('main', { name: '成员管理', exact: true })).toBeVisible()
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      )
      await expect(page.locator('.member-heading, .page-heading')).toHaveCount(0)
      await expect(page.getByRole('row')).toHaveCount(3)
      await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
      const layout = await page.evaluate(() => {
        const main = document.querySelector('main')!
        const workspace = document.querySelector('.workspace')!.getBoundingClientRect()
        const mainRect = main.getBoundingClientRect()
        const filter = document
          .getElementById('members-filter-title')!
          .closest('section')!
          .getBoundingClientRect()
        const list = document
          .getElementById('members-list-title')!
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
          rowHeight: document.querySelector('.member-table tbody tr')!.getBoundingClientRect()
            .height,
          paginationGap:
            document.querySelector('.member-pagination')!.getBoundingClientRect().top -
            document.querySelector('.member-table')!.getBoundingClientRect().bottom,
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
      await expect(modal.getByLabel('用户 ID', { exact: true })).toBeVisible()
      const box = await modal.boundingBox()
      expect(box!.width).toBeLessThanOrEqual(viewport.width - 24)
      await modal.getByRole('button', { name: '取消', exact: true }).click()
      await expect(modal).toBeHidden()
    }
  }
  await page.setViewportSize({ width: 720, height: 500 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  const modal = await openCreate(page)
  await expect(modal.getByLabel('用户 ID', { exact: true })).toBeVisible()
  await modal.getByRole('button', { name: '取消', exact: true }).click()
  expect(runtimeErrors).toEqual([])
})
