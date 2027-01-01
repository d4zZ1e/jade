import { expect, test } from './fixtures'
import { expectNoAutoFocus } from './helpers'

const openSettings = async (page: import('@playwright/test').Page) => {
  await page.getByRole('button', { name: '设置', exact: true }).click()
  const drawer = page.locator('.settings-drawer')
  await expect(drawer).toBeVisible()
  await expectNoAutoFocus(drawer)
  return drawer
}

const pressSlider = async (
  slider: import('@playwright/test').Locator,
  key: 'ArrowLeft' | 'ArrowRight',
  times: number,
) => {
  await slider.focus()
  for (let index = 0; index < times; index += 1) await slider.press(key)
}

const startTabMotionProbe = (page: import('@playwright/test').Page) =>
  page.evaluate(() => {
    const drawer = document.querySelector('.settings-drawer')!
    const samples: { opacity: number; y: number; scale: number }[] = []
    const record = () => {
      drawer.querySelectorAll<HTMLElement>('.n-tab-pane').forEach((pane) => {
        const style = getComputedStyle(pane)
        const transform = style.transform === 'none' ? null : new DOMMatrixReadOnly(style.transform)
        samples.push({
          opacity: Number(style.opacity),
          y: transform?.f ?? 0,
          scale: transform?.a ?? 1,
        })
      })
    }
    const observer = new MutationObserver(record)
    observer.observe(drawer, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['class', 'style'],
    })
    const probe = window as Window & {
      __settingsTabSamples?: typeof samples
      __settingsTabObserver?: MutationObserver
    }
    probe.__settingsTabObserver?.disconnect()
    probe.__settingsTabSamples = samples
    probe.__settingsTabObserver = observer
  })

const readTabMotionProbe = (page: import('@playwright/test').Page) =>
  page.evaluate(() => {
    const probe = window as Window & {
      __settingsTabSamples?: { opacity: number; y: number; scale: number }[]
      __settingsTabObserver?: MutationObserver
    }
    probe.__settingsTabObserver?.disconnect()
    return probe.__settingsTabSamples ?? []
  })

const selectAnimation = async (
  page: import('@playwright/test').Page,
  drawer: import('@playwright/test').Locator,
  label: string,
) => {
  await drawer.getByRole('combobox', { name: '动画类型' }).click()
  await page.locator('.n-base-select-option').filter({ hasText: label }).click()
}

test('点击设置打开抽屉，主题偏好、配色与圆角即时生效并持久化', async ({ page }) => {
  await page.goto('/')
  const drawer = await openSettings(page)

  const themeTab = drawer.getByRole('tab', { name: '主题设置' })
  const layoutTab = drawer.getByRole('tab', { name: '框架布局' })
  await expect(themeTab).toHaveAttribute('aria-selected', 'true')
  await expect(layoutTab).toBeVisible()
  const closeButton = drawer.getByRole('button', { name: '关闭设置' })
  await expect(closeButton).toHaveClass(/control-ripple/)
  if (await page.evaluate(() => matchMedia('(pointer: coarse)').matches)) {
    const box = await closeButton.boundingBox()
    expect(box!.width).toBeGreaterThanOrEqual(44)
    expect(box!.height).toBeGreaterThanOrEqual(44)
  }
  await expect(closeButton).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  await expect(closeButton).toHaveCSS('border-top-width', '0px')
  const modeAlignment = await drawer
    .locator('.theme-mode-tabs .n-radio-button')
    .filter({ hasText: '浅色' })
    .evaluate((element) => {
      const button = element.getBoundingClientRect()
      const icon = element.querySelector('svg')!.getBoundingClientRect()
      return {
        horizontal: Math.abs((button.left + button.right) / 2 - (icon.left + icon.right) / 2),
        vertical: Math.abs((button.top + button.bottom) / 2 - (icon.top + icon.bottom) / 2),
      }
    })
  expect(modeAlignment.horizontal).toBeLessThan(1)
  expect(modeAlignment.vertical).toBeLessThan(1)
  const copyrightAlignment = await page.locator('.workspace-footer').evaluate((element) => {
    const footer = element.getBoundingClientRect()
    const copyright = element
      .querySelector<HTMLElement>('.footer-copyright')!
      .getBoundingClientRect()
    return Math.abs((footer.left + footer.right) / 2 - (copyright.left + copyright.right) / 2)
  })
  expect(copyrightAlignment).toBeLessThan(1)
  expect(
    await drawer.evaluate((element) => {
      const body = element.querySelector<HTMLElement>('.n-drawer-body')!
      const content = element.querySelector<HTMLElement>('.settings-sections')!
      return {
        body: body.scrollWidth <= body.clientWidth,
        content: content.scrollWidth <= content.clientWidth,
      }
    }),
  ).toEqual({ body: true, content: true })

  await drawer.locator('.theme-mode-tabs .n-radio-button').filter({ hasText: '深色' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')

  await drawer.getByRole('button', { name: '使用森屿绿配色' }).click()
  await expect
    .poll(() =>
      page.evaluate(() =>
        getComputedStyle(document.documentElement).getPropertyValue('--color-primary').trim(),
      ),
    )
    .toBe('#63E2B7')

  await pressSlider(drawer.getByRole('slider', { name: '圆角大小' }), 'ArrowRight', 2)
  await expect
    .poll(() =>
      page.evaluate(() =>
        getComputedStyle(document.documentElement).getPropertyValue('--radius-control').trim(),
      ),
    )
    .toBe('12px')
  await expect(page.locator('.topbar-search .n-input')).toHaveCSS('border-radius', '12px')

  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect
    .poll(() =>
      page.evaluate(() =>
        getComputedStyle(document.documentElement).getPropertyValue('--color-primary').trim(),
      ),
    )
    .toBe('#63E2B7')
  await expect
    .poll(() =>
      page.evaluate(() =>
        getComputedStyle(document.documentElement).getPropertyValue('--radius-control').trim(),
      ),
    )
    .toBe('12px')

  const reopened = await openSettings(page)
  await expect(reopened.getByRole('radio', { name: '深色', exact: true })).toBeChecked()
  await expect(reopened.getByRole('button', { name: '使用森屿绿配色' })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await page.keyboard.press('Escape')
  await expect(reopened).toBeHidden()
  await expect(page.getByRole('button', { name: '设置', exact: true })).toBeFocused()
})

test('框架布局设置即时应用并可键盘切换 Tabs', async ({ page }) => {
  await page.goto('/')
  const drawer = await openSettings(page)
  const themeTab = drawer.getByRole('tab', { name: '主题设置' })
  const layoutTab = drawer.getByRole('tab', { name: '框架布局' })

  await themeTab.focus()
  await page.keyboard.press('ArrowRight')
  await expect(layoutTab).toBeFocused()
  await expect(layoutTab).toHaveAttribute('aria-selected', 'true')

  await drawer.getByRole('switch', { name: '显示面包屑图标' }).click()
  await expect(page.locator('.breadcrumb-icon')).toBeVisible()

  const breadcrumbSwitch = drawer.getByRole('switch', { name: '显示面包屑', exact: true })
  await breadcrumbSwitch.click()
  await expect(page.locator('.breadcrumb')).toHaveCount(0)
  await breadcrumbSwitch.click()
  await expect(page.locator('.breadcrumb-icon')).toBeVisible()

  const footerSwitch = drawer.getByRole('switch', { name: '显示底栏', exact: true })
  await footerSwitch.click()
  await expect(page.locator('.workspace-footer')).toHaveCount(0)
  await footerSwitch.click()
  await expect(page.locator('.workspace-footer')).toBeVisible()

  await drawer.getByRole('switch', { name: '固定底栏' }).click()
  await expect(page.locator('.workspace-footer--fixed')).toBeVisible()

  const copyright = drawer.getByRole('textbox', { name: '底栏版权信息' })
  await copyright.fill('© 2026 交互测试')
  await expect(page.locator('.workspace-footer')).toContainText('© 2026 交互测试')

  await drawer.getByRole('combobox', { name: '动画类型' }).click()
  await page.locator('.n-base-select-option').filter({ hasText: '无动画' }).click()
  await expect(drawer.getByRole('combobox', { name: '动画类型' })).toContainText('无动画')

  await drawer.getByRole('switch', { name: '显示顶栏' }).click()
  await expect(page.locator('.topbar')).toHaveCount(0)
  await drawer.getByRole('button', { name: '关闭设置' }).click()
  await expect(drawer).toBeHidden()
  await expect(page.getByRole('button', { name: '打开设置' })).toBeFocused()

  await page.getByRole('button', { name: '打开设置' }).click()
  await expect(drawer).toBeVisible()
  await drawer.getByRole('tab', { name: '框架布局' }).click()
  await drawer.getByRole('switch', { name: '显示顶栏' }).click()
  await expect(page.locator('.topbar')).toBeVisible()
  await drawer.getByRole('button', { name: '关闭设置' }).click()
  await expect(drawer).toBeHidden()

  await page.reload()
  await expect(page.locator('.breadcrumb-icon')).toBeVisible()
  await expect(page.locator('.workspace-footer--fixed')).toContainText('© 2026 交互测试')
  const reopened = await openSettings(page)
  await reopened.getByRole('tab', { name: '框架布局' }).click()
  await expect(reopened.getByRole('switch', { name: '显示面包屑图标' })).toBeChecked()
  await expect(reopened.getByRole('combobox', { name: '动画类型' })).toContainText('无动画')
})

test('设置抽屉 Tabs 跟随动画类型并支持无动画', async ({ page }) => {
  await page.goto('/')
  const drawer = await openSettings(page)
  const themeTab = drawer.getByRole('tab', { name: '主题设置' })
  const layoutTab = drawer.getByRole('tab', { name: '框架布局' })

  await startTabMotionProbe(page)
  await layoutTab.click()
  await expect(layoutTab).toHaveAttribute('aria-selected', 'true')
  await page.waitForTimeout(400)
  const slideSamples = await readTabMotionProbe(page)
  expect(slideSamples.some(({ opacity, y }) => opacity < 0.99 && Math.abs(y) > 0.5)).toBe(true)

  await selectAnimation(page, drawer, '淡入淡出')
  await startTabMotionProbe(page)
  await themeTab.click()
  await expect(themeTab).toHaveAttribute('aria-selected', 'true')
  await page.waitForTimeout(400)
  const fadeSamples = await readTabMotionProbe(page)
  expect(
    fadeSamples.some(
      ({ opacity, y, scale }) => opacity < 0.99 && Math.abs(y) < 0.1 && Math.abs(scale - 1) < 0.001,
    ),
  ).toBe(true)

  await layoutTab.click()
  await expect(layoutTab).toHaveAttribute('aria-selected', 'true')
  await page.waitForTimeout(400)
  await selectAnimation(page, drawer, '缩放淡入')
  await startTabMotionProbe(page)
  await themeTab.click()
  await expect(themeTab).toHaveAttribute('aria-selected', 'true')
  await page.waitForTimeout(400)
  const zoomSamples = await readTabMotionProbe(page)
  expect(zoomSamples.some(({ opacity, scale }) => opacity < 0.99 && scale < 0.999)).toBe(true)

  await layoutTab.click()
  await expect(layoutTab).toHaveAttribute('aria-selected', 'true')
  await page.waitForTimeout(400)
  await selectAnimation(page, drawer, '无动画')
  await startTabMotionProbe(page)
  await themeTab.click()
  await expect(themeTab).toHaveAttribute('aria-selected', 'true')
  await page.waitForTimeout(300)
  const noneSamples = await readTabMotionProbe(page)
  expect(
    noneSamples.every(({ opacity, y, scale }) => opacity === 1 && y === 0 && scale === 1),
  ).toBe(true)
})

test('减少动态效果时设置抽屉 Tabs 直接切换', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/')
  const drawer = await openSettings(page)
  await expect(drawer.locator('.n-tabs-pane-wrapper')).toHaveCount(0)
  await drawer.getByRole('tab', { name: '框架布局' }).click()
  await expect(drawer.locator('#settings-animation-title')).toBeVisible()
  await expect(drawer.locator('.n-tab-pane[aria-labelledby="settings-tab-layout"]')).toHaveCSS(
    'opacity',
    '1',
  )
})

test('桌面侧栏宽度、折叠宽度与折叠菜单名生效并持久化', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name === 'mobile', '侧栏尺寸仅在桌面与平板布局可见')
  await page.setViewportSize({ width: 1440, height: 1000 })
  await page.goto('/')
  const drawer = await openSettings(page)
  await drawer.getByRole('tab', { name: '框架布局' }).click()

  await pressSlider(drawer.getByRole('slider', { name: '侧边栏宽度' }), 'ArrowRight', 5)
  await pressSlider(drawer.getByRole('slider', { name: '折叠宽度' }), 'ArrowRight', 2)
  await pressSlider(drawer.getByRole('slider', { name: '顶栏高度' }), 'ArrowRight', 4)
  await pressSlider(drawer.getByRole('slider', { name: '底栏高度' }), 'ArrowRight', 2)
  await drawer.getByRole('switch', { name: '折叠后显示菜单名' }).click()
  await drawer.getByRole('button', { name: '关闭设置' }).click()
  await expect(drawer).toBeHidden()

  const sidebar = page.locator('.sidebar')
  await expect.poll(async () => (await sidebar.boundingBox())?.width).toBeCloseTo(220, 0)
  await expect(page.locator('.topbar')).toHaveCSS('height', '64px')
  await expect(page.locator('.workspace-footer')).toHaveCSS('height', '40px')

  await page.getByRole('button', { name: '收起侧边栏' }).click()
  await expect.poll(async () => (await sidebar.boundingBox())?.width).toBeCloseTo(64, 0)
  await expect(sidebar.locator('.nav-label')).toHaveCount(3)
  await expect(sidebar.getByRole('link', { name: '租户管理', exact: true })).toContainText(
    '租户管理',
  )
  const layout = await page.evaluate(() => ({
    sidebarWidth: document.querySelector('.sidebar')!.getBoundingClientRect().width,
    workspaceLeft: document.querySelector('.workspace')!.getBoundingClientRect().left,
  }))
  expect(layout.workspaceLeft).toBeCloseTo(layout.sidebarWidth, 0)

  await page.reload()
  await expect.poll(async () => (await sidebar.boundingBox())?.width).toBeCloseTo(64, 0)
  await expect(sidebar.locator('.nav-label')).toHaveCount(3)
})
