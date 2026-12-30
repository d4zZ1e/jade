import { expect, test } from '@playwright/test'

test('页面直达、标题、刷新与活动导航', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  for (const [path, title] of [
    ['/', '开发起点'],
    ['/examples', '组件示例'],
    ['/settings', '偏好设置'],
  ]) {
    await page.goto(path!)
    await expect(page).toHaveTitle(`${title} · Jade Scaffold`)
    const mobile = (page.viewportSize()?.width ?? 1440) < 768
    if (mobile) await page.getByRole('button', { name: '打开导航' }).click()
    await expect(page.getByRole('link', { name: title!, exact: true })).toHaveAttribute(
      'aria-current',
      'page',
    )
    if (mobile) await page.keyboard.press('Escape')
    await page.reload()
    await expect(page.getByRole('main')).toBeVisible()
    await expect(page).toHaveTitle(`${title} · Jade Scaffold`)
  }
  expect(errors).toEqual([])
})

test('设计断点和横屏下布局不溢出', async ({ page }) => {
  for (const [width, height] of [
    [375, 812],
    [768, 1024],
    [1024, 768],
    [1440, 1000],
    [812, 375],
  ]) {
    await page.setViewportSize({ width: width!, height: height! })
    await page.goto('/settings')
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
    ).toBe(true)
  }
})

test('未知页面可恢复至首页', async ({ page }) => {
  await page.goto('/unknown-page')
  await expect(page).toHaveTitle('页面不存在 · Jade Scaffold')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('这一页暂时没有找到')
  await page.getByRole('link', { name: '返回首页', exact: true }).click()
  await expect(page).toHaveURL('/')
})

test('键盘跳转与移动抽屉焦点恢复', async ({ page }) => {
  await page.goto('/')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('link', { name: '跳转到主内容' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('main')).toBeFocused()
  const mobile = (page.viewportSize()?.width ?? 1440) < 768
  if (mobile) {
    const trigger = page.getByRole('button', { name: '打开导航' })
    await trigger.focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('button', { name: '关闭导航' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(trigger).toBeFocused()
    await trigger.click()
  }
  const link = page.getByRole('link', { name: '组件示例', exact: true })
  await link.focus()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL('/examples')
  await expect(page.getByRole('main')).toBeFocused()
})

test('历史后退恢复滚动且焦点不会覆盖位置', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 500 })
  await page.goto('/settings')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await page.evaluate(() => window.scrollTo(0, 180))
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(180)
  await page.getByRole('link', { name: '组件示例', exact: true }).click()
  await expect(page.getByRole('main')).toBeFocused()
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0)
  await page.goBack()
  await expect(page).toHaveURL('/settings')
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(180)
})
