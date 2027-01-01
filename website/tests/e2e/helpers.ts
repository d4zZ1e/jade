import { expect } from '@playwright/test'
import type { Locator, Page } from '@playwright/test'

export const navigateTo = async (page: Page, title: string) => {
  if ((page.viewportSize()?.width ?? 1440) < 768)
    await page.getByRole('button', { name: '打开导航' }).click()
  await page.getByRole('link', { name: title, exact: true }).click()
}

export const messageToast = (page: Page, text: string) =>
  page.locator('.n-message').filter({ hasText: text }).last()

export const expectNoAutoFocus = async (container: Locator) => {
  await expect
    .poll(() => container.evaluate((element) => element.contains(document.activeElement)))
    .toBe(false)
}
