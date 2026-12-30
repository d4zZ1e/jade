import { expect, test } from '@playwright/test'

test('首页可以从生产预览访问', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/')
  await expect(page.getByRole('main')).toBeVisible()
  await expect(page).toHaveTitle(/Jade Scaffold/)
  expect(errors).toEqual([])
})
