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

test('工作台 Header 展示面包屑、预留搜索框与右侧入口', async ({ page }, testInfo) => {
  await page.goto('/examples')
  const topbar = page.locator('.topbar')
  const breadcrumb = topbar.getByRole('navigation', { name: '面包屑' })
  await expect(breadcrumb).toContainText('工作空间')
  await expect(breadcrumb.locator('[aria-current="page"]')).toHaveText('组件示例')

  const search = topbar.getByRole('textbox', { name: '全局搜索（暂未开放）' })
  await expect(search).toBeVisible()
  await expect(search).toHaveAttribute('placeholder', '搜索')
  await expect(search).toHaveAttribute('autocomplete', 'off')
  const shortcuts = topbar.locator('.search-shortcuts')
  await expect(shortcuts).toHaveAttribute('aria-hidden', 'true')
  await expect(shortcuts.locator('.search-key')).toHaveText(['⌘', 'K'])
  expect(
    await topbar.locator('.header-search-input').evaluate((element) => {
      const style = getComputedStyle(element)
      return {
        borderRadius: style.borderRadius,
        fontSize: style.fontSize,
        hasBackground: style.backgroundColor !== 'rgba(0, 0, 0, 0)',
      }
    }),
  ).toEqual({ borderRadius: '14px', fontSize: '14px', hasBackground: true })
  await search.focus()
  await expect
    .poll(() =>
      topbar
        .locator('.topbar-search')
        .evaluate((element) => getComputedStyle(element, '::before').animationName),
    )
    .toBe('control-ripple')

  const settings = topbar.getByRole('button', { name: '设置', exact: true })
  const language = topbar.getByRole('button', { name: '切换语言', exact: true })
  const avatar = topbar.getByRole('button', { name: '账户：Jade', exact: true })
  for (const control of [settings, language, avatar]) {
    await expect(control).toBeVisible()
  }

  if (testInfo.project.name === 'desktop') {
    const geometry = await topbar.evaluate((element) => {
      const left = (selector: string) =>
        element.querySelector(selector)!.getBoundingClientRect().left
      return {
        breadcrumb: left('.breadcrumb'),
        search: left('.topbar-search'),
        settings: left('[aria-label="设置"]'),
        language: left('[aria-label="切换语言"]'),
        avatar: left('[aria-label="账户：Jade"]'),
      }
    })
    expect(geometry.breadcrumb).toBeLessThan(geometry.search)
    expect(geometry.search).toBeLessThan(geometry.settings)
    expect(geometry.settings).toBeLessThan(geometry.language)
    expect(geometry.language).toBeLessThan(geometry.avatar)
  }

  const currentUrl = page.url()
  await settings.click()
  await expect(page.locator('.settings-drawer')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.locator('.settings-drawer')).toBeHidden()
  await language.click()
  await avatar.click()
  await expect(page).toHaveURL(currentUrl)
  await expect(breadcrumb.locator('[aria-current="page"]')).toHaveText('组件示例')
})

test('宽屏下正文与侧栏保持紧凑且对齐', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name === 'mobile', '紧凑侧栏间距用于桌面与平板布局')
  await page.setViewportSize({ width: 1920, height: 1000 })
  await page.goto('/settings')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  const geometry = await page.evaluate(() => {
    const sidebar = document.querySelector('.sidebar')!.getBoundingClientRect()
    const main = document.querySelector('.main-content')!.getBoundingClientRect()
    const heading = document.querySelector('.page-heading')!.getBoundingClientRect()
    const breadcrumb = document.querySelector('.breadcrumb')!.getBoundingClientRect()
    return {
      sidebarWidth: sidebar.width,
      sidebarRight: sidebar.right,
      mainLeft: main.left,
      contentGap: heading.left - sidebar.right,
      breadcrumbGap: breadcrumb.left - sidebar.right,
    }
  })
  expect(geometry.sidebarWidth).toBeLessThanOrEqual(232)
  expect(geometry.mainLeft).toBeCloseTo(geometry.sidebarRight, 0)
  expect(geometry.contentGap).toBeCloseTo(24, 0)
  expect(geometry.breadcrumbGap).toBeCloseTo(24, 0)
  expect(geometry.contentGap).toBeCloseTo(geometry.breadcrumbGap, 0)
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
  const content = page.locator('.workspace-scroll .n-scrollbar-container')
  await content.evaluate((element) => {
    element.scrollTop = 180
  })
  await expect.poll(() => content.evaluate((element) => element.scrollTop)).toBe(180)
  await page.getByRole('link', { name: '组件示例', exact: true }).click()
  await expect(page.getByRole('main')).toBeFocused()
  await expect.poll(() => content.evaluate((element) => element.scrollTop)).toBe(0)
  await page.goBack()
  await expect(page).toHaveURL('/settings')
  await expect.poll(() => content.evaluate((element) => element.scrollTop)).toBe(180)
  expect(await page.evaluate(() => window.scrollY)).toBe(0)
})

test('正文区域使用 Naive UI NScrollbar 独立滚动', async ({ page }, testInfo) => {
  await page.goto('/examples')
  const workspace = page.locator('.workspace')
  const contentScroll = workspace.locator('.workspace-scroll')
  const container = contentScroll.locator('.n-scrollbar-container')
  const topbar = workspace.locator('.topbar')
  await expect(contentScroll).toHaveCount(1)
  const setup = await workspace.evaluate((element) => {
    const scrollRoot = element.querySelector('.workspace-scroll')!
    const scrollContainer = element.querySelector('.n-scrollbar-container')!
    return {
      workspaceOverflow: getComputedStyle(element).overflowY,
      scrollOverflow: getComputedStyle(scrollRoot).overflowY,
      nativeScrollbar: getComputedStyle(scrollContainer).scrollbarWidth,
    }
  })
  expect(setup).toEqual({
    workspaceOverflow: 'hidden',
    scrollOverflow: 'hidden',
    nativeScrollbar: 'none',
  })
  const metrics = await container.evaluate((element) => ({
    clientHeight: element.clientHeight,
    scrollHeight: element.scrollHeight,
  }))
  expect(metrics.scrollHeight).toBeGreaterThan(metrics.clientHeight)
  if (testInfo.project.name === 'desktop') {
    await contentScroll.hover()
    await expect(
      contentScroll.locator('.n-scrollbar-rail--vertical .n-scrollbar-rail__scrollbar'),
    ).toBeVisible()
  }
  const topbarBefore = await topbar.boundingBox()
  await container.evaluate((element) => {
    element.scrollTop = element.scrollHeight
  })
  await expect.poll(() => container.evaluate((element) => element.scrollTop)).toBeGreaterThan(0)
  const topbarAfter = await topbar.boundingBox()
  expect(topbarAfter?.y).toBe(topbarBefore?.y)
  expect(await page.evaluate(() => window.scrollY)).toBe(0)
})

test('桌面侧栏可收起、保留图标 tooltip 并记住状态', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name === 'mobile', '折叠侧栏仅用于桌面与平板布局')
  await page.goto('/')
  const welcome = page.getByRole('link', { name: '查看组件示例' })
  await welcome.focus()
  expect(
    await welcome.evaluate((element) => ({
      before: getComputedStyle(element, '::before').animationName,
      after: getComputedStyle(element, '::after').animationName,
      color: getComputedStyle(element, '::before').borderTopColor,
    })),
  ).toEqual({
    before: 'control-ripple',
    after: 'control-ripple',
    color: 'rgb(37, 99, 235)',
  })
  const toggle = page.locator('.sidebar-toggle')
  await toggle.focus()
  expect(
    await toggle.evaluate((element) => ({
      before: getComputedStyle(element, '::before').animationName,
      after: getComputedStyle(element, '::after').animationName,
      color: getComputedStyle(element, '::before').borderTopColor,
    })),
  ).toEqual({
    before: 'control-ripple',
    after: 'control-ripple',
    color: 'rgb(37, 99, 235)',
  })
  const sidebar = page.locator('.sidebar')
  const expandedWidth = (await sidebar.boundingBox())!.width
  const homeLink = sidebar.getByRole('link', { name: '开发起点', exact: true })
  await expect(homeLink).toContainText('开发起点')
  const measureToggle = (name: string) =>
    page.getByRole('button', { name }).evaluate((button) => {
      const aside = button.closest('.sidebar')!
      const nav = aside.querySelector('nav')!
      const sidebarRect = aside.getBoundingClientRect()
      const buttonRect = button.getBoundingClientRect()
      return {
        leftInset: buttonRect.left - sidebarRect.left,
        rightInset: sidebarRect.right - buttonRect.right,
        bottomInset: sidebarRect.bottom - buttonRect.bottom,
        gapAfterNavigation: buttonRect.top - nav.getBoundingClientRect().bottom,
      }
    })
  const expandedControl = await measureToggle('收起侧边栏')
  expect(Math.abs(expandedControl.leftInset)).toBeLessThanOrEqual(1)
  expect(Math.abs(expandedControl.rightInset)).toBeLessThanOrEqual(1)
  expect(Math.abs(expandedControl.bottomInset)).toBeLessThanOrEqual(1)
  expect(expandedControl.gapAfterNavigation).toBeGreaterThan(0)
  await expect(page.locator('.sidebar-toggle')).toContainText('收起侧边栏')

  await page.getByRole('button', { name: '收起侧边栏' }).click()
  await expect(page.getByRole('button', { name: '展开侧边栏' })).toBeVisible()
  await expect(sidebar.locator('.nav-label')).toHaveCount(0)
  await expect(homeLink).toHaveAttribute('aria-label', '开发起点')
  await expect(homeLink.locator('svg')).toBeVisible()
  await expect
    .poll(async () => (await sidebar.boundingBox())?.width ?? expandedWidth)
    .toBeLessThan(80)
  const collapsedControl = await measureToggle('展开侧边栏')
  expect(Math.abs(collapsedControl.leftInset)).toBeLessThanOrEqual(1)
  expect(Math.abs(collapsedControl.rightInset)).toBeLessThanOrEqual(1)
  expect(Math.abs(collapsedControl.bottomInset)).toBeLessThanOrEqual(1)
  expect(collapsedControl.gapAfterNavigation).toBeGreaterThan(0)
  await expect(page.locator('.sidebar-toggle')).not.toContainText('收起侧边栏')
  const layout = await page.evaluate(() => ({
    sidebar: document.querySelector('.sidebar')!.getBoundingClientRect().width,
    workspaceLeft: document.querySelector('.workspace')!.getBoundingClientRect().left,
  }))
  expect(layout.workspaceLeft).toBeCloseTo(layout.sidebar, 0)

  await homeLink.hover()
  await expect(page.locator('.n-tooltip').filter({ hasText: '开发起点' })).toBeVisible()
  const examplesLink = sidebar.getByRole('link', { name: '组件示例', exact: true })
  await examplesLink.hover()
  await expect(page.locator('.n-tooltip').filter({ hasText: '组件示例' })).toBeVisible()

  await page.reload()
  await expect(page.getByRole('button', { name: '展开侧边栏' })).toBeVisible()
  await expect(sidebar.locator('.nav-label')).toHaveCount(0)
  await page.getByRole('button', { name: '展开侧边栏' }).click()
  await expect(page.getByRole('button', { name: '收起侧边栏' })).toBeVisible()
  await expect(sidebar.locator('.nav-label')).toHaveCount(4)
})

test('侧栏使用 Naive UI Scrollbar 并随主题显示蓝色滑块', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name === 'mobile', 'NScrollbar 侧栏用于桌面与平板布局')
  await page.setViewportSize({ width: 1440, height: 420 })
  await page.goto('/')
  const sidebar = page.locator('.sidebar')
  const scrollbar = sidebar.locator('.n-scrollbar')
  const container = sidebar.locator('.n-scrollbar-container')
  await expect(scrollbar).toHaveCount(1)
  const scrollSetup = await sidebar.evaluate((element) => {
    const scrollbarRoot = element.querySelector('.n-scrollbar')!
    const scrollContainer = element.querySelector('.n-scrollbar-container')!
    return {
      sidebarOverflow: getComputedStyle(element).overflowY,
      scrollbarOverflow: getComputedStyle(scrollbarRoot).overflowY,
      containerScrollbarWidth: getComputedStyle(scrollContainer).scrollbarWidth,
    }
  })
  expect(scrollSetup).toEqual({
    sidebarOverflow: 'hidden',
    scrollbarOverflow: 'hidden',
    containerScrollbarWidth: 'none',
  })
  const metrics = await container.evaluate((element) => ({
    clientHeight: element.clientHeight,
    scrollHeight: element.scrollHeight,
  }))
  expect(metrics.scrollHeight).toBeGreaterThan(metrics.clientHeight)

  await scrollbar.hover()
  const thumb = sidebar.locator('.n-scrollbar-rail--vertical .n-scrollbar-rail__scrollbar')
  await expect(thumb).toBeVisible()
  const scrollbarTheme = await scrollbar.evaluate((element) => {
    const style = getComputedStyle(element)
    return {
      color: style.getPropertyValue('--n-scrollbar-color').trim(),
      colorHover: style.getPropertyValue('--n-scrollbar-color-hover').trim(),
    }
  })
  expect(scrollbarTheme.color).toContain('#2563EB')
  expect(scrollbarTheme.color).toContain('40%')
  expect(scrollbarTheme.colorHover).toContain('#2563EB')
  expect(scrollbarTheme.colorHover).toContain('70%')

  await container.evaluate((element) => {
    element.scrollTop = element.scrollHeight
  })
  await expect.poll(() => container.evaluate((element) => element.scrollTop)).toBeGreaterThan(0)
  const toggle = page.getByRole('button', { name: '收起侧边栏' })
  await expect(toggle).toBeInViewport()
  const toggleBottom = await toggle.evaluate((element) => element.getBoundingClientRect().bottom)
  expect(toggleBottom).toBeCloseTo(420, 0)
})
