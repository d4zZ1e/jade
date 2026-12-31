import { expect, test } from './fixtures'

test('根地址从生产预览进入租户管理', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/')
  await expect(page).toHaveURL('/tenants')
  await expect(page.getByRole('main', { name: '租户管理', exact: true })).toBeVisible()
  await expect(page).toHaveTitle(/Jade Scaffold/)
  expect(errors).toEqual([])
})
