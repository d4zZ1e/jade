import { describe, expect, it } from 'vitest'
import { validateEmail, validateName } from '@/components/examples/profile-validation'

describe('表单字段边界', () => {
  it.each([1, 41])('名称 %s 字符无效', (length) => {
    expect(validateName('字'.repeat(length))).toBeTruthy()
  })
  it.each([2, 40])('名称 %s 字符有效', (length) => {
    expect(validateName(`  ${'字'.repeat(length)}  `)).toBeUndefined()
  })
  it('按 Unicode 字符计数并拒绝空白', () => {
    expect(validateName('𠮷')).toBeTruthy()
    expect(validateName('𠮷野')).toBeUndefined()
    expect(validateName('   ')).toBeTruthy()
  })
  it.each(['', ' ', 'jade', 'jade@', '@example.com', 'a b@example.com'])(
    '拒绝无效邮箱 %s',
    (email) => {
      expect(validateEmail(email)).toBeTruthy()
    },
  )
  it.each(['jade@example.com', '  jade+dev@example.com  '])('有效邮箱 %s', (email) => {
    expect(validateEmail(email)).toBeUndefined()
  })
})
