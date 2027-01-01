import { test as base } from '@playwright/test'
import type { Page } from '@playwright/test'

// 工作台回归使用隔离的本地会话，不访问真实 IAM；只在首次文档初始化时注入。
export const installAuthenticatedSession = async (page: Page) => {
  await page.addInitScript(() => {
    const marker = 'jade:e2e:session-seeded'
    if (sessionStorage.getItem(marker)) return
    sessionStorage.setItem(
      'jade-scaffold:auth:v1',
      JSON.stringify({
        user: { id: '9007199254740993', name: 'Jade' },
        workspaces: [
          {
            id: 'platform',
            scope: 'PLATFORM',
            name: '平台管理中心',
          },
          {
            id: 'tenant:1001',
            scope: 'TENANT',
            tenantId: '1001',
            name: '测试租户',
          },
        ],
        defaultWorkspaceId: 'tenant:1001',
        selectedWorkspaceId: 'platform',
        accessToken: 'e2e-access',
        refreshToken: 'e2e-refresh',
        accessExpiresAt: Date.now() + 86400000,
        refreshExpiresAt: Date.now() + 1296000000,
      }),
    )
    sessionStorage.setItem(marker, 'true')
  })
}

export const installTenantListMock = async (page: Page) => {
  await page.route(/\/api\/v1\/tenants(?:\?.*)?$/, (route) => {
    const url = new URL(route.request().url())
    const data =
      url.searchParams.get('status') === 'disabled'
        ? []
        : [
            {
              id: '1001',
              code: 'test-tenant',
              name: '测试租户',
              status: 'active',
              created_at: '2026-12-31T00:00:00Z',
              updated_at: '2026-12-31T00:00:00Z',
            },
          ]
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data,
        request_id: 'test-request',
        pagination: {
          page: Number(url.searchParams.get('page') || 1),
          page_size: Number(url.searchParams.get('page_size') || 20),
          total: data.length,
          total_pages: data.length ? 1 : 0,
          has_next: false,
        },
      },
    })
  })
}

export const tenantOverviewFixture = {
  tenant_id: '1001',
  code: 'test-tenant',
  name: '测试租户',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2027-01-01T08:30:00Z',
  runtime_seconds: 90061,
  member_count: 12,
  active_member_count: 9,
  disabled_member_count: 2,
  removed_member_count: 1,
  role_count: 4,
  active_role_count: 3,
  disabled_role_count: 1,
  system_role_count: 1,
  custom_role_count: 3,
  available_permission_count: 11,
  member_role_assignment_count: 7,
  role_permission_grant_count: 15,
}

export const installTenantOverviewMock = async (page: Page) => {
  await page.route(/\/api\/v1\/tenant\/overview(?:\?.*)?$/, (route) => {
    if (route.request().method() !== 'GET') return route.fulfill({ status: 405, json: {} })
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data: tenantOverviewFixture,
        request_id: 'test-request',
      },
    })
  })
}

export const installUserListMock = async (page: Page) => {
  await page.route(/\/api\/v1\/users(?:\?.*)?$/, (route) => {
    const url = new URL(route.request().url())
    const data =
      url.searchParams.get('status') === 'disabled'
        ? []
        : [
            {
              id: '2001',
              username: 'jade',
              email: 'jade@example.com',
              display_name: 'Jade Admin',
              status: 'active',
              created_at: '2026-12-31T00:00:00Z',
              updated_at: '2026-12-31T00:00:00Z',
            },
          ]
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data,
        request_id: 'test-request',
        pagination: {
          page: Number(url.searchParams.get('page') || 1),
          page_size: Number(url.searchParams.get('page_size') || 20),
          total: data.length,
          total_pages: data.length ? 1 : 0,
          has_next: false,
        },
      },
    })
  })
}

export const installRoleListMock = async (page: Page) => {
  await page.route(/\/api\/v1\/platform\/roles(?:\?.*)?$/, (route) => {
    const url = new URL(route.request().url())
    const data =
      url.searchParams.get('status') === 'disabled'
        ? []
        : [
            {
              id: '3001',
              tenant_id: null,
              code: 'platform.auditor',
              name: '平台审计员',
              description: '只读审计平台配置',
              status: 'active',
              is_system: false,
              created_at: '2026-12-31T00:00:00Z',
              updated_at: '2026-12-31T00:00:00Z',
              version: 1,
            },
          ]
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data,
        request_id: 'test-request',
        pagination: {
          page: Number(url.searchParams.get('page') || 1),
          page_size: Number(url.searchParams.get('page_size') || 20),
          total: data.length,
          total_pages: data.length ? 1 : 0,
          has_next: false,
        },
      },
    })
  })
}

export const installTenantRoleListMock = async (page: Page) => {
  await page.route(/\/api\/v1\/tenant\/roles(?:\?.*)?$/, (route) => {
    if (route.request().method() !== 'GET') return route.fulfill({ status: 405, json: {} })
    const url = new URL(route.request().url())
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data: [],
        request_id: 'test-request',
        pagination: {
          page: Number(url.searchParams.get('page') || 1),
          page_size: Number(url.searchParams.get('page_size') || 20),
          total: 0,
          total_pages: 0,
          has_next: false,
        },
      },
    })
  })
}

export const installMemberListMock = async (page: Page) => {
  await page.route(/\/api\/v1\/tenant\/members(?:\?.*)?$/, (route) => {
    const url = new URL(route.request().url())
    const status = url.searchParams.get('status')
    const data =
      status && status !== 'active'
        ? []
        : [
            {
              id: '4001',
              tenant_id: '1001',
              user_id: '2001',
              status: 'active',
              created_at: '2026-12-31T00:00:00Z',
              updated_at: '2026-12-31T00:00:00Z',
            },
          ]
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data,
        request_id: 'test-request',
        pagination: {
          page: Number(url.searchParams.get('page') || 1),
          page_size: Number(url.searchParams.get('page_size') || 20),
          total: data.length,
          total_pages: data.length ? 1 : 0,
          has_next: false,
        },
      },
    })
  })
}

export const test = base.extend({
  page: async ({ page }, use) => {
    await installAuthenticatedSession(page)
    await installTenantListMock(page)
    await installTenantOverviewMock(page)
    await installUserListMock(page)
    await installRoleListMock(page)
    await installTenantRoleListMock(page)
    await installMemberListMock(page)
    await use(page)
  },
})
export { expect } from '@playwright/test'
