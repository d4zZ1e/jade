import { expect, test } from '@playwright/test'
import type { Locator, Page } from '@playwright/test'
import { navigateTo } from './helpers'

const readStates = (target: Locator) =>
  target.evaluateAll((elements) =>
    elements.map((element) => {
      const style = getComputedStyle(element)
      return { opacity: style.opacity, transform: style.transform }
    }),
  )

const expectSettled = async (target: Locator, count: number) => {
  await expect
    .poll(() => readStates(target))
    .toEqual(Array.from({ length: count }, () => ({ opacity: '1', transform: 'none' })))
}

const readPageState = (page: Page) =>
  page.locator('.motion-page').evaluate((element) => {
    const style = getComputedStyle(element)
    return { opacity: style.opacity, transform: style.transform }
  })

test('工作台页面切换使用 Motion 转场，登录页保持独立静态', async ({ page }) => {
  await page.goto('/')
  await expect(page.locator('.motion-page')).toHaveCount(1)
  await expect(page.locator('main h1')).toContainText('为下一次开发')
  await expect.poll(() => readPageState(page)).toEqual({ opacity: '1', transform: 'none' })

  await navigateTo(page, '组件示例')
  await expect(page).toHaveURL('/examples')
  await expect(page.locator('.motion-page')).toHaveCount(1)
  await expect(page.locator('main h1')).toHaveText('让想法，变成可用的交互')
  await expect.poll(() => readPageState(page)).toEqual({ opacity: '1', transform: 'none' })

  await page.goto('/login')
  await expect(page.locator('.motion-page')).toHaveCount(0)
  await expect(page.locator('.login-card')).toHaveCSS('transform', 'none')
})

test('首页滚动显现与技术卡片、命令列表交错入场', async ({ page }) => {
  await page.goto('/')
  const grid = page.locator('.technology-grid')
  const cards = grid.locator('.technology-card')
  await grid.scrollIntoViewIfNeeded()
  await expect(grid).toHaveCSS('display', 'grid')
  await expect(cards).toHaveCount(4)
  await expectSettled(cards, 4)

  const commands = page.locator('.commands')
  const rows = commands.locator(':scope > div')
  await commands.scrollIntoViewIfNeeded()
  await expect(rows).toHaveCount(4)
  await expectSettled(rows, 4)

  const note = page.locator('.extension-note')
  await note.scrollIntoViewIfNeeded()
  await expect(note).toHaveCSS('display', 'flex')
  await expectSettled(note, 1)
})

test('动效示例在常用视口下不产生横向溢出', async ({ page }) => {
  for (const [width, height] of [
    [375, 812],
    [768, 1024],
    [1024, 768],
    [1440, 1000],
  ]) {
    await page.setViewportSize({ width: width!, height: height! })
    await page.goto('/examples')
    await expect(page.locator('[aria-labelledby="motion-title"]')).toBeVisible()
    const fits = await page.evaluate(() => {
      const container = document.querySelector<HTMLElement>(
        '.workspace-scroll .n-scrollbar-container',
      )
      return {
        page: document.documentElement.scrollWidth <= window.innerWidth,
        content: Boolean(container && container.scrollWidth <= container.clientWidth),
      }
    })
    expect(fits).toEqual({ page: true, content: true })
  }
})

test('动效示例支持交错重播与折叠展开', async ({ page }) => {
  await page.goto('/examples')
  const panel = page.locator('[aria-labelledby="motion-title"]')
  await panel.scrollIntoViewIfNeeded()
  const grid = panel.locator('.motion-preview-grid')
  const cards = grid.locator('.motion-preview-card')
  await expect(grid).toHaveCSS('display', 'grid')
  await expect(cards).toHaveCount(4)
  await expectSettled(cards, 4)

  await cards.first().evaluate((element) => element.setAttribute('data-motion-probe', '1'))
  await panel.getByRole('button', { name: '重播列表动画' }).click()
  await expect(panel.locator('.motion-preview-card[data-motion-probe]')).toHaveCount(0)
  await expectSettled(cards, 4)

  const collapse = panel.locator('.motion-collapse')
  const toggle = panel.locator('button[aria-controls="motion-details"]')
  const readCollapse = () =>
    collapse.evaluate((element) => ({
      height: Math.round(element.getBoundingClientRect().height),
      inert: (element as HTMLElement).inert,
      hidden: element.getAttribute('aria-hidden'),
      text: element.textContent?.includes('减少动态效果') ?? false,
    }))
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')
  expect(await readCollapse()).toEqual({ height: 0, inert: true, hidden: 'true', text: true })

  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-expanded', 'true')
  await expect(toggle).toHaveText('收起动画说明')
  await expect.poll(async () => (await readCollapse()).height).toBeGreaterThan(40)
  expect(await readCollapse()).toMatchObject({ inert: false, hidden: null, text: true })

  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')
  await expect(toggle).toHaveText('展开动画说明')
  await expect.poll(async () => (await readCollapse()).height).toBe(0)
  expect(await readCollapse()).toMatchObject({ inert: true, hidden: 'true' })
})

test('减少动态效果时页面与组件直接呈现最终状态', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/examples')
  const panel = page.locator('[aria-labelledby="motion-title"]')
  await panel.scrollIntoViewIfNeeded()
  const cards = panel.locator('.motion-preview-card')
  await expect(cards).toHaveCount(4)
  expect(await readStates(cards)).toEqual(
    Array.from({ length: 4 }, () => ({ opacity: '1', transform: 'none' })),
  )

  const collapse = panel.locator('.motion-collapse')
  const toggle = panel.locator('button[aria-controls="motion-details"]')
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-expanded', 'true')
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
      }),
  )
  const expanded = await collapse.evaluate((element) => ({
    height: element.getBoundingClientRect().height,
    opacity: getComputedStyle(element).opacity,
    inert: (element as HTMLElement).inert,
  }))
  expect(expanded.height).toBeGreaterThan(40)
  expect(expanded.opacity).toBe('1')
  expect(expanded.inert).toBe(false)

  const counter = page.locator('[aria-labelledby="counter-title"]')
  await counter.getByRole('button', { name: '增加计数' }).click()
  await expect(counter.getByTestId('shared-count')).toHaveText('1')

  await navigateTo(page, '偏好设置')
  await expect(page).toHaveURL('/settings')
  expect(await readPageState(page)).toEqual({ opacity: '1', transform: 'none' })
})

test('数字滚动保留视觉动画且仅向辅助技术播报最终值', async ({ page }) => {
  await page.goto('/')
  const counter = page.locator('[aria-labelledby="counter-title"]')
  const display = counter.getByTestId('shared-count')
  const live = counter.locator('[aria-live="polite"]')
  await expect(display).toHaveAttribute('aria-hidden', 'true')
  await expect(live).toHaveText('共享计数：0 次')

  await counter.getByRole('button', { name: '增加计数' }).click()
  await expect(display).toHaveText('1')
  await expect(live).toHaveText('共享计数：1 次')
})
