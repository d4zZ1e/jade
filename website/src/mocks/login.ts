import type { LoginCredentials } from '@/types/login'
import { waitForDemo } from './delay'

// 仅演示加载周期，不发送、保存或回显凭据，不创建登录会话。
export const submitLogin = async (
  _credentials: LoginCredentials,
  signal: AbortSignal,
): Promise<void> => {
  await waitForDemo(signal)
}
