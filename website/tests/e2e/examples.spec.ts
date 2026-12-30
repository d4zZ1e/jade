import { expect, test } from '@playwright/test'
import { navigateTo } from './helpers'

test('数据表加载、空数据与失败重试', async ({ page }) => {
  await page.goto('/examples')
  await expect(page.getByRole('columnheader', { name: '名称', exact: true })).toBeVisible()
  await expect(page.getByRole('cell', { name: '应用入口示例' })).toBeVisible()
  await page.getByText('空数据', { exact: true }).click()
  await expect(page.getByRole('status').filter({ hasText: '正在加载示例数据' })).toBeVisible()
  await expect(page.getByText('暂无示例数据')).toBeVisible()
  await page.getByText('加载失败', { exact: true }).click()
  await expect(page.getByText('加载未完成', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: '重试', exact: true }).click()
  await expect(page.getByRole('cell', { name: '应用入口示例' })).toBeVisible()
})

test('合法提交有加载与成功反馈，并保留输入和用户焦点', async ({ page }) => {
  await page.goto('/examples')
  await page.locator('#profile-name').fill('Jade')
  await page.locator('#profile-email').fill('jade@example.com')
  await page.getByRole('button', { name: '提交示例' }).click()
  await expect(page.getByRole('button', { name: '正在提交' })).toBeDisabled()
  await page.locator('#profile-name').focus()
  await expect(page.getByRole('status').filter({ hasText: '示例提交成功' })).toBeVisible()
  await expect(page.locator('#profile-name')).toHaveValue('Jade')
  await expect(page.locator('#profile-name')).toBeFocused()
  await page.getByRole('button', { name: '重置表单' }).click()
  await expect(page.locator('#profile-name')).toHaveValue('')
})

test('离开提交页后不出现过期反馈', async ({ page }) => {
  await page.goto('/examples')
  await page.locator('#profile-name').fill('Jade')
  await page.locator('#profile-email').fill('jade@example.com')
  await page.getByRole('button', { name: '提交示例' }).click()
  await navigateTo(page, '开发起点')
  await expect(page.getByText('示例提交成功，输入已保留。')).toHaveCount(0)
  await navigateTo(page, '组件示例')
  await expect(page.getByRole('button', { name: '提交示例' })).toBeEnabled()
  await expect(page.locator('#profile-name')).toHaveValue('')
})

test('表单多错摘要、单错焦点与输入保留', async ({ page }) => {
  await page.goto('/examples')
  await page.getByRole('button', { name: '提交示例' }).click()
  const summary = page.locator('[aria-labelledby="error-summary-title"]')
  await expect(summary).toBeFocused()
  await expect(summary.getByRole('link')).toHaveCount(2)
  await summary.getByRole('link').first().click()
  await expect(page.locator('#profile-name')).toBeFocused()
  await page.locator('#profile-name').fill('Jade')
  await page.locator('#profile-email').fill('invalid')
  await page.getByRole('button', { name: '提交示例' }).click()
  await expect(page.locator('#profile-email')).toBeFocused()
  await expect(page.locator('#profile-name')).toHaveValue('Jade')
  await expect(page.locator('#profile-email')).toHaveAttribute('aria-invalid', 'true')
  await expect(page.locator('#profile-email-error')).toHaveText(/有效邮箱/)
})

test('共享计数跨页保持，刷新清零且不影响主题', async ({ page }) => {
  await page.goto('/settings')
  await page.getByText('深色', { exact: true }).click()
  await navigateTo(page, '组件示例')
  await page.getByRole('button', { name: '增加计数' }).click({ clickCount: 2 })
  await expect(page.getByTestId('shared-count')).toHaveText('2')
  await navigateTo(page, '开发起点')
  await expect(page.getByTestId('shared-count')).toHaveText('2')
  await page.getByRole('button', { name: '重置计数' }).click()
  await expect(page.getByTestId('shared-count')).toHaveText('0')
  await page.getByRole('button', { name: '增加计数' }).click()
  await page.reload()
  await expect(page.getByTestId('shared-count')).toHaveText('0')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
})

test('工作台输入框复用全局边框与波纹焦点反馈', async ({ page }) => {
  await page.goto('/examples')
  const field = page.locator('.input-ripple-field').first()
  const name = page.locator('#profile-name')
  await name.focus()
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
      rippleColor: pseudo.borderTopColor,
    }
  })
  expect(focus).toEqual({
    outlineStyle: 'none',
    borderWidth: '2px',
    boxShadow: 'none',
    rippleName: 'control-ripple',
    afterRippleName: 'control-ripple',
    rippleColor: 'rgb(37, 99, 235)',
  })

  await page.getByRole('button', { name: '提交示例' }).click()
  const summary = page.locator('[aria-labelledby="error-summary-title"]')
  await expect(summary).toBeFocused()
  await summary.getByRole('link').first().click()
  await expect(name).toBeFocused()
  await expect
    .poll(() =>
      field.evaluate((element) => ({
        errorClass: element.classList.contains('is-error'),
        borderColor: getComputedStyle(element.querySelector('.n-input__state-border')!)
          .borderTopColor,
        rippleColor: getComputedStyle(element, '::before').borderTopColor,
      })),
    )
    .toEqual({
      errorClass: true,
      borderColor: 'rgb(185, 28, 28)',
      rippleColor: 'rgb(185, 28, 28)',
    })

  await page.emulateMedia({ reducedMotion: 'reduce' })
  const reduced = await field.evaluate(
    (element) => getComputedStyle(element, '::before').animationDuration,
  )
  expect(parseFloat(reduced)).toBeLessThan(0.001)

  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.goto('/settings')
  await page.getByText('深色', { exact: true }).click()
  await page.goto('/examples')
  await page.locator('#profile-name').focus()
  await expect
    .poll(() =>
      page
        .locator('.input-ripple-field')
        .first()
        .evaluate((element) => ({
          borderColor: getComputedStyle(element.querySelector('.n-input__state-border')!)
            .borderTopColor,
          rippleColor: getComputedStyle(element, '::before').borderTopColor,
        })),
    )
    .toEqual({ borderColor: 'rgb(96, 165, 250)', rippleColor: 'rgb(96, 165, 250)' })
})

test('工作台按钮与选择控件使用统一外框波纹', async ({ page }) => {
  await page.goto('/examples')
  await expect(page.getByRole('cell', { name: '应用入口示例' })).toBeVisible()
  const reload = page.getByRole('button', { name: '重新加载' })
  await reload.focus()
  expect(
    await reload.evaluate((element) => ({
      before: getComputedStyle(element, '::before').animationName,
      after: getComputedStyle(element, '::after').animationName,
      color: getComputedStyle(element, '::before').borderTopColor,
      pointerEvents: getComputedStyle(element, '::before').pointerEvents,
    })),
  ).toEqual({
    before: 'control-ripple',
    after: 'control-ripple',
    color: 'rgb(37, 99, 235)',
    pointerEvents: 'none',
  })

  const radioButton = page.locator('.n-radio-button').first()
  await page.getByRole('radio', { name: '正常', exact: true }).focus()
  await expect
    .poll(() =>
      radioButton
        .locator('.n-radio-button__state-border')
        .evaluate((element) => getComputedStyle(element).boxShadow),
    )
    .toBe('none')
  expect(
    await radioButton.evaluate((element) => {
      const style = getComputedStyle(element)
      const stateBorder = element.querySelector('.n-radio-button__state-border')!
      const splitor = element.parentElement!.querySelector('.n-radio-group__splitor')!
      return {
        borderWidth: style.borderTopWidth,
        borderLeftWidth: style.borderLeftWidth,
        borderTopLeftRadius: style.borderTopLeftRadius,
        outlineStyle: style.outlineStyle,
        stateBorderDisplay: getComputedStyle(stateBorder).display,
        stateBorderBoxShadow: getComputedStyle(stateBorder).boxShadow,
        splitorDisplay: getComputedStyle(splitor).display,
      }
    }),
  ).toEqual({
    borderWidth: '1px',
    borderLeftWidth: '1px',
    borderTopLeftRadius: '8px',
    outlineStyle: 'none',
    stateBorderDisplay: 'block',
    stateBorderBoxShadow: 'none',
    splitorDisplay: 'inline-block',
  })
  expect(
    await radioButton.evaluate((element) => ({
      before: getComputedStyle(element, '::before').animationName,
      after: getComputedStyle(element, '::after').animationName,
      color: getComputedStyle(element, '::before').borderTopColor,
    })),
  ).toEqual({
    before: 'control-ripple',
    after: 'control-ripple',
    color: 'rgb(37, 99, 235)',
  })

  await page.emulateMedia({ reducedMotion: 'reduce' })
  expect(
    parseFloat(
      await radioButton.evaluate(
        (element) => getComputedStyle(element, '::before').animationDuration,
      ),
    ),
  ).toBeLessThan(0.001)
})
