import { describe, expect, it } from 'vitest'
import { resolveAppTitle } from '@/config/env'

describe('应用标题', () => {
  it.each([undefined, null, '', '   ', 42])('空白或非法值 %s 使用默认标题', (value) => {
    expect(resolveAppTitle(value)).toBe('Jade Scaffold')
  })
  it('保留自定义标题并去除首尾空白', () => {
    expect(resolveAppTitle('  开发工作台  ')).toBe('开发工作台')
  })
})
