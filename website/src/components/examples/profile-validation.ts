export type ProfileField = 'name' | 'email'
export type Profile = Record<ProfileField, string>

export const validateName = (value: unknown): string | undefined => {
  const length = typeof value === 'string' ? [...value.trim()].length : 0
  if (length < 2 || length > 40) return '请输入 2–40 个字符的名称。'
}

export const validateEmail = (value: unknown): string | undefined => {
  if (typeof value !== 'string' || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value.trim()))
    return '请输入有效邮箱，例如 jade@example.com。'
}
