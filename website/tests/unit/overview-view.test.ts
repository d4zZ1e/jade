import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { flushPromises } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import WorkspaceOverviewView from '@/views/WorkspaceOverviewView.vue'
import * as api from '@/api/overview'
import { AUTH_SESSION_KEY } from '@/stores/auth'
import type { TenantOverview } from '@/types/overview'
import { messageText, mountWithMessage } from './message-provider'

vi.mock('@/api/overview', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/overview')>()),
  getTenantOverview: vi.fn(),
}))

const overview: TenantOverview = {
  tenant_id: '1001',
  code: 'test-tenant',
  name: '星河租户',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2027-01-01T08:30:00Z',
  runtime_seconds: 90061,
  member_count: 128,
  active_member_count: 120,
  disabled_member_count: 6,
  removed_member_count: 2,
  role_count: 14,
  active_role_count: 12,
  disabled_role_count: 2,
  system_role_count: 3,
  custom_role_count: 11,
  available_permission_count: 28,
  member_role_assignment_count: 36,
  role_permission_grant_count: 47,
}
let wrapper: VueWrapper | undefined
const seedSession = (permissions: Record<string, string[]>) => {
  sessionStorage.setItem(
    AUTH_SESSION_KEY,
    JSON.stringify({
      user: { id: '9007199254740993', name: 'Jade' },
      workspaces: [
        {
          id: 'tenant:1001',
          scope: 'TENANT',
          tenantId: '1001',
          name: '星河租户',
        },
      ],
      defaultWorkspaceId: 'tenant:1001',
      selectedWorkspaceId: 'tenant:1001',
      accessToken: 'access-token',
      refreshToken: 'refresh-token',
      accessExpiresAt: Date.now() + 86400000,
      refreshExpiresAt: Date.now() + 1296000000,
      permissions,
    }),
  )
}
const mountView = async (permissions: Record<string, string[]>) => {
  setActivePinia(createPinia())
  seedSession(permissions)
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/workspace', component: { template: '<div />' } },
      { path: '/members', component: { template: '<div />' } },
      { path: '/tenant-roles', component: { template: '<div />' } },
    ],
  })
  await router.push('/workspace')
  await router.isReady()
  wrapper = mountWithMessage(WorkspaceOverviewView, { global: { plugins: [router] } })
  await flushPromises()
  return wrapper
}
beforeEach(() => {
  vi.clearAllMocks()
  sessionStorage.clear()
  vi.mocked(api.getTenantOverview).mockResolvedValue(overview)
})
afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
})

describe('租户总览页面', () => {
  it('以卡片展示租户身份、四项指标和快捷入口', async () => {
    const view = await mountView({
      'tenant:1001': ['iam:overview:read', 'iam:member:read', 'iam:role:read'],
    })
    expect(api.getTenantOverview).toHaveBeenCalledWith(expect.any(AbortSignal))
    expect(view.get('h1').text()).toBe('租户总览')
    expect(view.get('#tenant-overview-name').text()).toBe('星河租户')
    expect(view.text()).toContain('test-tenant')
    expect(view.text()).toContain('已运行 1 天 1 小时')

    const cards = view.findAll('.metric-card')
    expect(cards).toHaveLength(4)
    expect(cards[0]!.text()).toContain('成员')
    expect(cards[0]!.text()).toContain('128')
    expect(cards[0]!.text()).toContain('启用 120')
    expect(cards[0]!.text()).toContain('停用 6')
    expect(cards[0]!.text()).toContain('移除 2')
    expect(cards[1]!.text()).toContain('角色')
    expect(cards[1]!.text()).toContain('14')
    expect(cards[1]!.text()).toContain('系统 3')
    expect(cards[1]!.text()).toContain('自定义 11')
    expect(cards[2]!.text()).toContain('可用权限')
    expect(cards[2]!.text()).toContain('28')
    expect(cards[2]!.text()).toContain('已授予 47 项')
    expect(cards[3]!.text()).toContain('角色分配')
    expect(cards[3]!.text()).toContain('36')

    expect(view.text()).toContain('租户信息')
    expect(view.text()).toContain('1001')
    expect(view.text()).toContain('2026')
    const quickLinks = view.findAll('.quick-link')
    expect(quickLinks.map((link) => link.text())).toEqual(['成员管理', '角色管理'])
    expect(quickLinks.map((link) => link.attributes('href'))).toEqual(['/members', '/tenant-roles'])
  })

  it('只有总览权限时不显示快捷入口卡', async () => {
    const view = await mountView({ 'tenant:1001': ['iam:overview:read'] })
    expect(view.find('.quick-links-card').exists()).toBe(false)
    expect(view.find('.overview-lower').classes()).not.toContain('has-quick-links')
  })

  it('加载失败显示简短错误，重试后恢复卡片', async () => {
    vi.mocked(api.getTenantOverview).mockRejectedValueOnce({ status: 403 })
    const view = await mountView({ 'tenant:1001': ['iam:overview:read'] })
    expect(view.text()).toContain('租户总览加载失败')
    expect(view.text()).toContain('没有查看租户总览的权限')
    expect(view.find('.metric-card').exists()).toBe(false)

    vi.mocked(api.getTenantOverview).mockResolvedValueOnce(overview)
    const retry = view.findAll('button').find((button) => button.text() === '重试')
    expect(retry).toBeDefined()
    await retry!.trigger('click')
    await flushPromises()
    expect(view.text()).not.toContain('租户总览加载失败')
    expect(view.get('#tenant-overview-name').text()).toBe('星河租户')
    expect(view.findAll('.metric-card')).toHaveLength(4)
  })

  it('刷新完成后通过 Message 提示', async () => {
    const view = await mountView({ 'tenant:1001': ['iam:overview:read'] })
    expect(messageText()).not.toContain('租户总览已刷新。')
    const refresh = view.findAll('button').find((button) => button.text() === '刷新')
    expect(refresh).toBeDefined()
    await refresh!.trigger('click')
    await flushPromises()
    expect(messageText()).toContain('租户总览已刷新。')
    expect(view.get('#tenant-overview-name').text()).toBe('星河租户')
  })
})
