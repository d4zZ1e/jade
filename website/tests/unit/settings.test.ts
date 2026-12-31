import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import {
  COPYRIGHT_MAX_LENGTH,
  DEFAULT_WORKSPACE_SETTINGS,
  WORKSPACE_SETTINGS_KEY,
  parseWorkspaceSettings,
  useWorkspaceSettingsStore,
} from '@/stores/settings'

beforeEach(() => {
  setActivePinia(createPinia())
  localStorage.clear()
})
afterEach(() => {
  vi.restoreAllMocks()
})

describe('工作台设置解析', () => {
  it.each([null, '', '{broken', 'null', '42', '[]'])('非法或缺失数据 %s 回退为默认设置', (raw) => {
    expect(parseWorkspaceSettings(raw)).toEqual(DEFAULT_WORKSPACE_SETTINGS)
  })

  it('保留合法字段并钳制越界数值、限制版权长度', () => {
    const parsed = parseWorkspaceSettings(
      JSON.stringify({
        palette: 'emerald',
        radius: 99,
        topbar: { visible: false, height: 10 },
        breadcrumb: { visible: false, showIcon: true },
        sidebar: { width: 999, collapsedWidth: 1, showCollapsedLabel: true },
        footer: {
          visible: true,
          fixed: true,
          height: 999,
          copyright: '版'.repeat(COPYRIGHT_MAX_LENGTH + 10),
        },
        animation: 'zoom',
      }),
    )
    expect(parsed).toMatchObject({
      palette: 'emerald',
      radius: 20,
      topbar: { visible: false, height: 56 },
      breadcrumb: { visible: false, showIcon: true },
      sidebar: { width: 280, collapsedWidth: 56, showCollapsedLabel: true },
      footer: { visible: true, fixed: true, height: 88 },
      animation: 'zoom',
    })
    expect(parsed.footer.copyright).toHaveLength(COPYRIGHT_MAX_LENGTH)
  })
})

describe('工作台设置保存与恢复', () => {
  it('所有设置变更都会保存，刷新后恢复', () => {
    const store = useWorkspaceSettingsStore()
    store.setPalette('violet')
    store.setRadius(12)
    store.updateTopbar({ visible: false, height: 64 })
    store.updateBreadcrumb({ visible: false, showIcon: true })
    store.updateSidebar({ width: 252, collapsedWidth: 80, showCollapsedLabel: true })
    store.updateFooter({
      visible: true,
      fixed: true,
      height: 80,
      copyright: '© 2026 Jade Team',
    })
    store.setAnimation('none')

    expect(JSON.parse(localStorage.getItem(WORKSPACE_SETTINGS_KEY)!)).toMatchObject({
      palette: 'violet',
      radius: 12,
      topbar: { visible: false, height: 64 },
      breadcrumb: { visible: false, showIcon: true },
      sidebar: { width: 252, collapsedWidth: 80, showCollapsedLabel: true },
      footer: { visible: true, fixed: true, height: 80, copyright: '© 2026 Jade Team' },
      animation: 'none',
    })

    store.$dispose()
    setActivePinia(createPinia())
    const restored = useWorkspaceSettingsStore()
    restored.initialize()
    expect(restored.palette).toBe('violet')
    expect(restored.radius).toBe(12)
    expect(restored.topbar).toMatchObject({ visible: false, height: 64 })
    expect(restored.breadcrumb).toMatchObject({ visible: false, showIcon: true })
    expect(restored.sidebar).toMatchObject({
      width: 252,
      collapsedWidth: 80,
      showCollapsedLabel: true,
    })
    expect(restored.footer).toMatchObject({
      visible: true,
      fixed: true,
      height: 80,
      copyright: '© 2026 Jade Team',
    })
    expect(restored.animation).toBe('none')
  })

  it('存储受限时仍可在当前会话修改全部设置', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('denied')
    })
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('denied')
    })
    const store = useWorkspaceSettingsStore()
    expect(() => store.initialize()).not.toThrow()
    expect(() => store.setPalette('rose')).not.toThrow()
    expect(() => store.setRadius(16)).not.toThrow()
    expect(() => store.updateTopbar({ visible: false })).not.toThrow()
    expect(() => store.updateSidebar({ showCollapsedLabel: true })).not.toThrow()
    expect(() => store.updateFooter({ fixed: true, copyright: '可编辑' })).not.toThrow()
    expect(() => store.setAnimation('fade')).not.toThrow()
    expect(store.palette).toBe('rose')
    expect(store.radius).toBe(16)
    expect(store.topbar.visible).toBe(false)
    expect(store.sidebar.showCollapsedLabel).toBe(true)
    expect(store.footer).toMatchObject({ fixed: true, copyright: '可编辑' })
    expect(store.animation).toBe('fade')
  })
})
