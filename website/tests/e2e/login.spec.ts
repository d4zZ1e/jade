import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'
import { navigateTo } from './helpers'

const fillLogin = async (page: Page) => {
  await page.getByLabel('租户', { exact: true }).fill('team')
  await page.getByLabel('用户名', { exact: true }).fill('jade')
  await page.getByLabel('密码', { exact: true }).fill('local-demo')
}

test('独立登录可直达、刷新且无工作台外壳', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.addInitScript(() => {
    new MutationObserver(() => {
      if (document.querySelector('.app-shell'))
        document.documentElement.dataset.sawWorkspace = 'true'
    }).observe(document, { childList: true, subtree: true })
  })
  await page.goto('/login')
  await expect(page).toHaveTitle('登录 · Jade Scaffold')
  await expect(page.getByRole('main')).toHaveCount(1)
  await expect(page.getByRole('heading', { name: '欢迎回来' })).toBeVisible()
  await expect(page.getByRole('navigation')).toHaveCount(0)
  await expect(page.locator('.sidebar, .topbar')).toHaveCount(0)
  expect(await page.locator('html').getAttribute('data-saw-workspace')).toBe(null)
  await expect(page.locator('input')).toHaveCount(3)
  await expect(page.getByLabel('密码', { exact: true })).toHaveAttribute('type', 'password')
  await expect(page.getByLabel('密码', { exact: true })).toHaveAttribute(
    'autocomplete',
    'current-password',
  )
  await page.reload()
  await expect(page.getByRole('heading', { name: '欢迎回来' })).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('link', { name: '跳转到主内容' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('main')).toBeFocused()
})

test('深色工作台进入蓝白登录后返回恢复主题，刷新不覆盖偏好', async ({ page }) => {
  await page.goto('/settings')
  await page.getByText('深色', { exact: true }).click()
  const saved = await page.evaluate(() => localStorage.getItem('jade-scaffold:appearance:v1'))
  await navigateTo(page, '登录')
  await expect(page).toHaveURL('/login')
  await expect(page.getByRole('main')).toBeFocused()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await expect(page.locator('html')).toHaveAttribute('data-variant', 'login')
  await page.reload()
  expect(await page.evaluate(() => localStorage.getItem('jade-scaffold:appearance:v1'))).toBe(saved)
  await page.goBack()
  await expect(page).toHaveURL('/settings')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(page.getByRole('radio', { name: /^深色/ })).toBeChecked()
})

test('登录保持蓝白且返回时采用最新系统偏好', async ({ page }) => {
  await page.goto('/settings')
  await navigateTo(page, '登录')
  await expect(page).toHaveURL('/login')
  await expect(page.getByRole('heading', { name: '欢迎回来' })).toBeVisible()
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await page.goBack()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
})

test('点击与 Enter 触发同步 loading、整表禁用及防重入', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-01-01T00:00:00Z') })
  await page.clock.pauseAt(new Date('2026-01-01T00:00:01Z'))
  await page.goto('/login')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  const form = page.getByRole('form', { name: '租户账号登录' })
  await expect(form).toHaveAttribute('aria-busy', 'true')
  for (const label of ['租户', '用户名', '密码']) {
    await expect(page.getByLabel(label, { exact: true })).toBeDisabled()
  }
  await expect(page.getByRole('button', { name: '登录中' })).toBeDisabled()
  await expect(page.getByRole('button', { name: '显示密码', exact: true })).toBeDisabled()
  await expect(page.getByRole('status')).toHaveText('登录中，请稍候。')
  expect(
    await page.getByRole('status').evaluate((element) => element.closest('[aria-busy="true"]')),
  ).toBe(null)
  await page.clock.runFor(300)
  await form.evaluate((element) => {
    element.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    element.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  })
  await page.keyboard.press('Enter')
  await page.clock.runFor(300)
  await expect(page.getByRole('status')).toContainText('待接入认证服务')
  for (const label of ['租户', '用户名', '密码']) {
    await expect(page.getByLabel(label, { exact: true })).toBeEnabled()
  }
  await expect(page.getByLabel('密码', { exact: true })).toHaveValue('local-demo')
  await expect(page.getByRole('button', { name: '显示密码', exact: true })).toBeEnabled()
  await page.getByLabel('密码', { exact: true }).press('Enter')
  await expect(page.getByRole('button', { name: '登录中' })).toBeDisabled()
  await page.clock.resume()
  await expect(page.getByRole('button', { name: '登录', exact: true })).toBeEnabled()
  await expect(page).toHaveURL('/login')
})

test('密码图标可切换显示与隐藏且不改变输入值或提交表单', async ({ page }) => {
  await page.goto('/login')
  const password = page.getByLabel('密码', { exact: true })
  const toggle = page.getByRole('button', { name: '显示密码', exact: true })

  await password.fill('local-demo')
  await expect(password).toHaveAttribute('type', 'password')
  await expect(toggle).toHaveAttribute('aria-pressed', 'false')
  await expect(toggle).toHaveAttribute('aria-controls', 'login-password')

  await toggle.focus()
  await page.keyboard.press('Enter')
  await expect(password).toHaveAttribute('type', 'text')
  await expect(password).toHaveValue('local-demo')
  await expect(page.getByRole('button', { name: '隐藏密码', exact: true })).toBeFocused()
  await expect(page.getByRole('button', { name: '隐藏密码', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await expect(page.getByRole('status')).toHaveText('')
  await expect(page).toHaveURL('/login')

  await page.getByRole('button', { name: '隐藏密码', exact: true }).click()
  await expect(password).toHaveAttribute('type', 'password')
  await expect(password).toHaveValue('local-demo')
  await expect(page.getByRole('button', { name: '显示密码', exact: true })).toHaveAttribute(
    'aria-pressed',
    'false',
  )
  await expect(page.getByRole('status')).toHaveText('')
  await expect(page).toHaveURL('/login')
})

test('校验错误仅显示在对应输入框下方，提交后聚焦首个无效字段', async ({ page }) => {
  await page.goto('/login')
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page.getByLabel('租户', { exact: true })).toBeFocused()
  await expect(page.locator('.login-errors')).toHaveCount(0)
  await expect(page.getByText('请检查以下')).toHaveCount(0)
  for (const [field, label] of [
    ['tenant', '租户'],
    ['username', '用户名'],
    ['password', '密码'],
  ] as const) {
    const input = page.getByLabel(label, { exact: true })
    const error = page.locator(`#login-${field}-error`)
    await expect(error).toBeVisible()
    await expect(error).toHaveText(`请输入${label}。`)
    await expect(input).toHaveAttribute('aria-invalid', 'true')
    const geometry = await page.evaluate((fieldName) => {
      const inputElement = document.getElementById(`login-${fieldName}`)
      const errorElement = document.getElementById(`login-${fieldName}-error`)
      const fieldElement = inputElement?.closest('.input-ripple-field')
      if (!inputElement || !errorElement || !fieldElement) return null
      return {
        fieldBottom: fieldElement.getBoundingClientRect().bottom,
        errorTop: errorElement.getBoundingClientRect().top,
        errorHeight: errorElement.getBoundingClientRect().height,
        inFeedback: errorElement.closest('.n-form-item-feedback-wrapper') !== null,
      }
    }, field)
    expect(geometry).not.toBe(null)
    expect(geometry!.errorHeight).toBeGreaterThan(0)
    expect(geometry!.errorTop).toBeGreaterThanOrEqual(geometry!.fieldBottom)
    expect(geometry!.inFeedback).toBe(true)
  }
  await page.getByLabel('租户', { exact: true }).fill('team')
  await page.getByLabel('用户名', { exact: true }).fill('jade')
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page.getByLabel('密码', { exact: true })).toBeFocused()
  await expect(page.getByLabel('密码', { exact: true })).toBeEnabled()
  await expect(page.getByLabel('密码', { exact: true })).toHaveAttribute(
    'aria-describedby',
    'login-password-error',
  )
})

test('卡片无外框且悬停无变化，输入聚焦显示水波纹', async ({ page }) => {
  await page.goto('/login')
  const card = page.locator('.login-card')
  const base = await card.evaluate((element) => {
    const style = getComputedStyle(element)
    return {
      borderStyle: style.borderTopStyle,
      borderWidth: style.borderTopWidth,
      shadow: style.boxShadow,
      transform: style.transform,
      transition: style.transitionProperty,
    }
  })
  expect(base.borderStyle).toBe('none')
  expect(base.borderWidth).toBe('0px')
  expect(base.shadow).not.toBe('none')
  expect(base.transform).toBe('none')
  expect(base.transition).not.toContain('transform')

  const canHover = await page.evaluate(
    () => matchMedia('(hover: hover) and (pointer: fine)').matches,
  )
  if (canHover) {
    await card.hover()
    await page.waitForTimeout(450)
    const hovered = await card.evaluate((element) => {
      const style = getComputedStyle(element)
      return { shadow: style.boxShadow, transform: style.transform }
    })
    expect(hovered.shadow).toBe(base.shadow)
    expect(hovered.transform).toBe('none')
    await page.mouse.move(0, 0)
    await page.waitForTimeout(100)
    expect(await card.evaluate((element) => getComputedStyle(element).transform)).toBe('none')
  }

  const field = page.locator('.input-ripple-field').first()
  const tenant = page.getByLabel('租户', { exact: true })
  await tenant.focus()
  await expect
    .poll(() =>
      field.evaluate(
        (element) =>
          getComputedStyle(element.querySelector('.n-input__state-border')!).borderTopColor,
      ),
    )
    .toBe('rgb(37, 99, 235)')
  const focus = await field.evaluate((element) => {
    const input = element.querySelector('.n-input')!
    const stateBorder = element.querySelector('.n-input__state-border')!
    const pseudo = getComputedStyle(element, '::before')
    return {
      outlineStyle: getComputedStyle(input).outlineStyle,
      borderWidth: getComputedStyle(stateBorder).borderTopWidth,
      boxShadow: getComputedStyle(stateBorder).boxShadow,
      rippleName: pseudo.animationName,
      afterRippleName: getComputedStyle(element, '::after').animationName,
    }
  })
  expect(focus.outlineStyle).toBe('none')
  expect(focus.borderWidth).toBe('2px')
  expect(focus.boxShadow).toBe('none')
  expect(focus.rippleName).toMatch(/^control-ripple/)
  expect(focus.afterRippleName).toMatch(/^control-ripple/)

  await page.emulateMedia({ reducedMotion: 'reduce' })
  const reduced = await field.evaluate((element) => {
    const pseudo = getComputedStyle(element, '::before')
    const cardStyle = getComputedStyle(document.querySelector('.login-card')!)
    return {
      rippleDuration: pseudo.animationDuration,
      cardTransform: cardStyle.transform,
      cardTransitionDuration: cardStyle.transitionDuration,
    }
  })
  expect(parseFloat(reduced.rippleDuration)).toBeLessThan(0.001)
  expect(reduced.cardTransform).toBe('none')
  expect(parseFloat(reduced.cardTransitionDuration)).toBeLessThan(0.001)

  await page.emulateMedia({ reducedMotion: 'no-preference' })
  const submit = page.getByRole('button', { name: '登录', exact: true })
  await submit.focus()
  const button = await submit.evaluate((element) => ({
    before: getComputedStyle(element, '::before').animationName,
    after: getComputedStyle(element, '::after').animationName,
    color: getComputedStyle(element, '::before').borderTopColor,
  }))
  expect(button).toEqual({
    before: 'control-ripple',
    after: 'control-ripple',
    color: 'rgb(37, 99, 235)',
  })
})

test('输入文字与左侧图标垂直中线一致', async ({ page }) => {
  await page.goto('/login')
  const field = page.locator('.input-ripple-field').first()
  const measure = () =>
    field.evaluate((element) => {
      const centerY = (node: Element | null) => {
        if (!node) return null
        const rect = node.getBoundingClientRect()
        return Number((rect.y + rect.height / 2).toFixed(2))
      }
      const input = element.querySelector('input')!
      const inputStyle = getComputedStyle(input)
      return {
        rootCenterY: centerY(element.querySelector('.n-input')),
        inputCenterY: centerY(input),
        iconCenterY: centerY(element.querySelector('.n-input__prefix svg')),
        placeholderCenterY: centerY(element.querySelector('.n-input__placeholder span')),
        inputHeight: input.getBoundingClientRect().height,
        lineHeight: inputStyle.lineHeight,
        fontSize: inputStyle.fontSize,
      }
    })
  const empty = await measure()
  expect(empty.iconCenterY).not.toBe(null)
  expect(Math.abs(empty.iconCenterY! - empty.rootCenterY!)).toBeLessThanOrEqual(0.5)
  expect(Math.abs(empty.iconCenterY! - empty.inputCenterY!)).toBeLessThanOrEqual(0.5)
  expect(Math.abs(empty.iconCenterY! - empty.placeholderCenterY!)).toBeLessThanOrEqual(0.5)
  expect(empty.inputHeight).toBe(48)
  expect(empty.lineHeight).toBe('48px')
  expect(empty.fontSize).toBe('16px')

  await page.getByLabel('租户', { exact: true }).fill('team')
  const typed = await measure()
  expect(Math.abs(typed.iconCenterY! - typed.rootCenterY!)).toBeLessThanOrEqual(0.5)
  expect(Math.abs(typed.iconCenterY! - typed.inputCenterY!)).toBeLessThanOrEqual(0.5)
})

test('离开登录取消处理，重新进入不保留密码', async ({ page }) => {
  await page.goto('/settings')
  await navigateTo(page, '登录')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await page.goBack()
  await expect(page).toHaveURL('/settings')
  await expect(page.getByText('登录交互已完成，待接入认证服务。')).toHaveCount(0)
  await page.goForward()
  await expect(page.getByRole('button', { name: '登录', exact: true })).toBeEnabled()
  await expect(page.getByLabel('密码', { exact: true })).toHaveValue('')
})

test('登录设计断点和横屏不溢出', async ({ page }) => {
  for (const [width, height] of [
    [375, 812],
    [768, 1024],
    [1024, 768],
    [1440, 1000],
    [812, 375],
  ]) {
    await page.setViewportSize({ width: width!, height: height! })
    await page.goto('/login')
    await expect(page.getByRole('button', { name: '登录', exact: true })).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
    const intro = await page.locator('.login-intro').boundingBox()
    const form = await page.locator('.login-form-panel').boundingBox()
    expect(intro).not.toBe(null)
    expect(form).not.toBe(null)
    if (width! >= 768) expect(form!.x).toBeGreaterThan(intro!.x)
    else expect(form!.y).toBeGreaterThan(intro!.y)
  }
})
