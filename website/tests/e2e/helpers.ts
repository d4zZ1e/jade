import type { Page } from '@playwright/test'

export const navigateTo = async (page: Page, title: string) => {
  if ((page.viewportSize()?.width ?? 1440) < 768)
    await page.getByRole('button', { name: '打开导航' }).click()
  await page.getByRole('link', { name: title, exact: true }).click()
}
