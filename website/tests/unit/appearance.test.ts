import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { APPEARANCE_KEY, useAppearanceStore } from '@/stores/appearance'

beforeEach(() => {
  setActivePinia(createPinia())
  localStorage.clear()
})
afterEach(() => {
  vi.unstubAllGlobals()
})

describe('主题偏好保存与恢复', () => {
  it.each([null, '', '{broken', 'null', '42', '{"mode":"other"}'])(
    '非法或缺失数据 %s 回退为 system',
    (raw) => {
      if (raw !== null) localStorage.setItem(APPEARANCE_KEY, raw)
      const store = useAppearanceStore()
      store.initialize()
      expect(store.mode).toBe('system')
    },
  )
  it.each(['light', 'dark', 'system'] as const)('恢复 %s', (mode) => {
    localStorage.setItem(APPEARANCE_KEY, JSON.stringify({ mode }))
    const store = useAppearanceStore()
    store.initialize()
    expect(store.mode).toBe(mode)
  })
  it('只保存主题模式并允许刷新后恢复', () => {
    const store = useAppearanceStore()
    store.setMode('dark')
    expect(JSON.parse(localStorage.getItem(APPEARANCE_KEY)!)).toEqual({ mode: 'dark' })
    store.$dispose()
    setActivePinia(createPinia())
    const restored = useAppearanceStore()
    restored.initialize()
    expect(restored.isDark).toBe(true)
  })
  it('存储读写失败时仍能启动和切换主题', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('denied')
    })
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('denied')
    })
    const store = useAppearanceStore()
    expect(() => store.initialize()).not.toThrow()
    expect(store.mode).toBe('system')
    store.setMode('dark')
    expect(store.isDark).toBe(true)
  })
})

describe('系统主题与监听生命周期', () => {
  it('响应系统变化，显式选择时不被覆盖，重复初始化只保留一个监听', () => {
    const listeners = new Set<(event: MediaQueryListEvent) => void>()
    const media = {
      matches: true,
      addEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) => {
        listeners.add(listener)
      },
      removeEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) => {
        listeners.delete(listener)
      },
    }
    vi.stubGlobal('matchMedia', () => media)
    const store = useAppearanceStore()
    store.initialize()
    expect(store.isDark).toBe(true)
    store.initialize()
    expect(listeners.size).toBe(1)
    listeners.forEach((listener) => listener({ matches: false } as MediaQueryListEvent))
    expect(store.resolvedTheme).toBe('light')
    store.setMode('dark')
    listeners.forEach((listener) => listener({ matches: false } as MediaQueryListEvent))
    expect(store.isDark).toBe(true)
    store.stopSystemTracking()
    expect(listeners.size).toBe(0)
    store.startSystemTracking()
    expect(listeners.size).toBe(1)
    store.$dispose()
    expect(listeners.size).toBe(0)
  })
  it('无检测能力或检测抛错时回退浅色', () => {
    vi.stubGlobal('matchMedia', undefined)
    const store = useAppearanceStore()
    store.initialize()
    expect(store.resolvedTheme).toBe('light')
    vi.stubGlobal('matchMedia', () => {
      throw new Error('unavailable')
    })
    expect(() => store.startSystemTracking()).not.toThrow()
    expect(store.resolvedTheme).toBe('light')
  })
})
