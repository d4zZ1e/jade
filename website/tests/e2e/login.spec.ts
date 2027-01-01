import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'
import {
  installAuthenticatedSession,
  installTenantListMock,
  installTenantOverviewMock,
} from './fixtures'

const authSessionKey = 'jade-scaffold:auth:v1'
const workspaceUser = { id: '9007199254740993', name: 'jade' }
const platformWorkspace = { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' }
const firstTenant = {
  id: 'tenant:1001',
  scope: 'TENANT',
  tenantId: '1001',
  name: '测试租户',
}
const secondTenant = {
  id: 'tenant:2001',
  scope: 'TENANT',
  tenantId: '2001',
  name: '团队租户',
}
const singleWorkspaceContext = {
  user: workspaceUser,
  workspaces: [platformWorkspace],
  defaultWorkspaceId: 'platform',
}
const multipleWorkspaceContext = {
  user: workspaceUser,
  workspaces: [platformWorkspace, firstTenant, secondTenant],
  defaultWorkspaceId: 'tenant:1001',
}
const loginTokens = {
  token_type: 'Bearer',
  access_token: 'e2e-access',
  expires_in: 86400,
  refresh_token: 'e2e-refresh',
  refresh_expires_in: 1296000,
  ...singleWorkspaceContext,
}
const multipleLoginTokens = {
  ...loginTokens,
  ...multipleWorkspaceContext,
}
const loginSuccess = {
  code: 200,
  message: 'success',
  data: loginTokens,
  request_id: 'test-request',
}
const multipleLoginSuccess = {
  ...loginSuccess,
  data: multipleLoginTokens,
}
const invalidCredentials = {
  code: 'AUTH.INVALID_CREDENTIALS',
  message: 'invalid credentials',
  data: null,
  request_id: 'test-request',
}

test.beforeEach(async ({ page }) => {
  await installTenantListMock(page)
  await installTenantOverviewMock(page)
  await page.route('**/api/v1/auth/login', (route) =>
    route.fulfill({ status: 401, json: invalidCredentials }),
  )
})

const fillLogin = async (page: Page) => {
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
  await expect(page.locator('input')).toHaveCount(2)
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

test('深色工作台会话失效进入深色登录页，登录后保持原页主题', async ({ page }) => {
  await installAuthenticatedSession(page)
  await page.route('**/api/v1/auth/login', (route) => route.fulfill({ json: loginSuccess }))
  await page.goto('/tenants')
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await page
    .locator('.settings-drawer .theme-mode-tabs .n-radio-button')
    .filter({ hasText: '深色' })
    .click()
  await page.keyboard.press('Escape')
  const saved = await page.evaluate(() => localStorage.getItem('jade-scaffold:appearance:v1'))
  await page.evaluate((key) => sessionStorage.removeItem(key), authSessionKey)
  await page.reload()
  await expect(page).toHaveURL('/login?redirect=/tenants')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(page.locator('html')).toHaveAttribute('data-variant', 'login')
  await page.reload()
  expect(await page.evaluate(() => localStorage.getItem('jade-scaffold:appearance:v1'))).toBe(saved)
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page).toHaveURL('/tenants')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await expect(
    page.locator('.settings-drawer').getByRole('radio', { name: '深色', exact: true }),
  ).toBeChecked()
})

test('登录页跟随系统偏好且返回原页时采用最新系统偏好', async ({ page }) => {
  await page.route('**/api/v1/auth/login', (route) => route.fulfill({ json: loginSuccess }))
  await page.goto('/tenants')
  await expect(page).toHaveURL('/login?redirect=/tenants')
  await expect(page.getByRole('heading', { name: '欢迎回来' })).toBeVisible()
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page).toHaveURL('/tenants')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
})

test('点击与 Enter 触发同步 loading、整表禁用及防重入，失败后可重试', async ({ page }) => {
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  let count = 0
  await page.route('**/api/v1/auth/login', async (route) => {
    count += 1
    await gate
    await route.fulfill({ status: 401, json: invalidCredentials })
  })
  await page.goto('/login')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  const form = page.getByRole('form', { name: '统一账号登录' })
  await expect(form).toHaveAttribute('aria-busy', 'true')
  for (const label of ['用户名', '密码']) {
    await expect(page.getByLabel(label, { exact: true })).toBeDisabled()
  }
  await expect(page.getByRole('button', { name: '登录中' })).toBeDisabled()
  await expect(page.getByRole('button', { name: '显示密码', exact: true })).toBeDisabled()
  await expect(page.getByRole('status')).toHaveText('登录中，请稍候。')
  expect(
    await page.getByRole('status').evaluate((element) => element.closest('[aria-busy="true"]')),
  ).toBe(null)
  await form.evaluate((element) => {
    element.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    element.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  })
  await expect.poll(() => count).toBe(1)
  release()
  await expect(page.getByRole('status')).toContainText('用户名或密码不正确')
  for (const label of ['用户名', '密码']) {
    await expect(page.getByLabel(label, { exact: true })).toBeEnabled()
  }
  await expect(page.getByLabel('密码', { exact: true })).toHaveValue('local-demo')
  await expect(page.getByRole('button', { name: '显示密码', exact: true })).toBeEnabled()
  await page.getByLabel('密码', { exact: true }).press('Enter')
  await expect.poll(() => count).toBe(2)
  await expect(page.getByRole('button', { name: '登录', exact: true })).toBeEnabled()
  await expect(page).toHaveURL('/login')
  expect(await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey)).toBe(null)
})

test('统一登录只提交用户名和密码，多工作空间进入选择页，选择平台后进入工作台并可退出', async ({
  page,
}) => {
  let body: unknown
  let cookieHeader: string | undefined
  let switchCount = 0
  await page
    .context()
    .addCookies([
      { name: 'jade-test-cookie', value: 'should-not-be-sent', url: 'http://127.0.0.1:4173' },
    ])
  await page.route('**/api/v1/auth/login', async (route) => {
    body = route.request().postDataJSON()
    cookieHeader = (await route.request().allHeaders()).cookie
    await route.fulfill({ json: multipleLoginSuccess })
  })
  await page.route('**/api/v1/auth/switch-tenant', async (route) => {
    switchCount += 1
    await route.fulfill({ json: multipleLoginSuccess })
  })
  await page.goto('/login')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page).toHaveURL((url) => url.pathname === '/workspaces')
  expect(new URL(page.url()).searchParams.get('redirect')).toBe('/tenants')
  expect(body).toEqual({
    username: 'jade',
    password: 'local-demo',
  })
  expect(body).not.toHaveProperty('tenant_id')
  expect(cookieHeader).toBeUndefined()
  await expect(page.getByRole('heading', { name: '选择工作空间', exact: true })).toBeVisible()
  await expect(page.locator('.login-card')).toBeVisible()
  await expect(page.locator('.login-intro')).toBeVisible()
  await expect(page.locator('.login-form-panel input')).toHaveCount(0)
  await expect(page.getByRole('button', { name: /^进入工作空间：/ })).toHaveCount(3)
  await expect(
    page.getByRole('button', { name: '进入工作空间：平台管理中心（平台工作空间）', exact: true }),
  ).toBeVisible()
  await expect(
    page.getByRole('button', { name: '进入工作空间：团队租户（租户工作空间）', exact: true }),
  ).toBeVisible()
  const saved = await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey)
  expect(saved).toContain('e2e-access')
  expect(saved).toContain('团队租户')
  expect(saved).toContain('"selectedWorkspaceId":null')
  expect(saved).not.toContain('local-demo')
  await page.reload()
  await expect(page.getByRole('heading', { name: '选择工作空间', exact: true })).toBeVisible()
  await page
    .getByRole('button', { name: '进入工作空间：平台管理中心（平台工作空间）', exact: true })
    .click()
  await expect(page).toHaveURL('/tenants')
  expect(switchCount).toBe(0)
  if ((page.viewportSize()?.width ?? 1440) < 768)
    await page.getByRole('button', { name: '打开导航' }).click()
  await expect(
    page.getByRole('button', { name: '切换工作空间，当前：平台管理中心', exact: true }),
  ).toBeVisible()
  if ((page.viewportSize()?.width ?? 1440) < 768) await page.keyboard.press('Escape')
  await expect(page.getByRole('button', { name: '账户：jade' })).toBeVisible()
  await expect(page.getByRole('navigation', { name: '主导航' }).getByRole('link')).toHaveCount(3)
  const account = page.getByRole('button', { name: '账户：jade' })
  await account.focus()
  await account.press('Enter')
  await expect(account).toHaveAttribute('aria-expanded', 'true')
  await account.press('ArrowDown')
  await account.press('Enter')
  await expect(page).toHaveURL('/login')
  expect(await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey)).toBe(null)
  await expect(page.getByLabel('密码', { exact: true })).toHaveValue('')
})

test('选择租户工作空间调用切换接口进入租户工作空间，侧栏可切回平台', async ({ page }) => {
  let body: unknown
  let authorization: string | undefined
  let switchCount = 0
  await page.route('**/api/v1/auth/login', (route) => route.fulfill({ json: multipleLoginSuccess }))
  await page.route('**/api/v1/auth/switch-tenant', async (route) => {
    switchCount += 1
    body = route.request().postDataJSON()
    authorization = route.request().headers().authorization
    await route.fulfill({
      json: {
        ...multipleLoginSuccess,
        data: {
          ...multipleLoginTokens,
          access_token: 'tenant-access',
          refresh_token: 'tenant-refresh',
          defaultWorkspaceId: 'tenant:2001',
        },
      },
    })
  })
  await page.goto('/login')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page).toHaveURL((url) => url.pathname === '/workspaces')
  await page
    .getByRole('button', { name: '进入工作空间：团队租户（租户工作空间）', exact: true })
    .click()
  await expect(page).toHaveURL('/workspace')
  await expect(page).toHaveTitle('租户总览 · Jade Scaffold')
  expect(body).toEqual({ tenant_id: '2001' })
  expect(authorization).toBe('Bearer e2e-access')
  const saved = JSON.parse(
    (await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey))!,
  )
  expect(saved.accessToken).toBe('tenant-access')
  expect(saved.refreshToken).toBe('tenant-refresh')
  expect(saved.selectedWorkspaceId).toBe('tenant:2001')
  expect(saved.defaultWorkspaceId).toBe('tenant:2001')
  expect(saved.workspaces).toHaveLength(3)
  if ((page.viewportSize()?.width ?? 1440) < 768)
    await page.getByRole('button', { name: '打开导航' }).click()
  await expect(
    page.getByRole('button', { name: '切换工作空间，当前：团队租户', exact: true }),
  ).toBeVisible()
  const navigation = page.getByRole('navigation', { name: '主导航' })
  await expect(navigation.getByRole('link')).toHaveCount(3)
  await expect(navigation.getByRole('link', { name: '租户总览', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '成员管理', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '角色管理', exact: true })).toBeVisible()
  await expect(navigation.getByRole('link', { name: '租户管理', exact: true })).toHaveCount(0)
  await page.getByRole('button', { name: '切换工作空间，当前：团队租户', exact: true }).click()
  await page.getByRole('menuitem', { name: /平台管理中心/ }).click()
  await expect(page).toHaveURL('/tenants')
  expect(switchCount).toBe(1)
  const switched = JSON.parse(
    (await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey))!,
  )
  expect(switched.selectedWorkspaceId).toBe('platform')
  expect(switched.accessToken).toBe('tenant-access')
})

test('仅有一个平台工作空间时登录后直接进入，不显示选择页', async ({ page }) => {
  let switchCount = 0
  await page.route('**/api/v1/auth/login', (route) => route.fulfill({ json: loginSuccess }))
  await page.route('**/api/v1/auth/switch-tenant', async (route) => {
    switchCount += 1
    await route.fulfill({ json: loginSuccess })
  })
  await page.goto('/login')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page).toHaveURL('/tenants')
  await expect(page.getByRole('heading', { name: '选择工作空间' })).toHaveCount(0)
  expect(switchCount).toBe(0)
  const saved = JSON.parse(
    (await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey))!,
  )
  expect(saved.selectedWorkspaceId).toBe('platform')
})

test('仅有一个租户工作空间时登录后自动切换并直接进入租户工作空间', async ({ page }) => {
  const tenantOnlyContext = {
    user: workspaceUser,
    workspaces: [secondTenant],
    defaultWorkspaceId: 'tenant:2001',
  }
  let body: unknown
  let authorization: string | undefined
  await page.route('**/api/v1/auth/login', (route) =>
    route.fulfill({
      json: {
        ...loginSuccess,
        data: { ...loginTokens, ...tenantOnlyContext },
      },
    }),
  )
  await page.route('**/api/v1/auth/switch-tenant', async (route) => {
    body = route.request().postDataJSON()
    authorization = route.request().headers().authorization
    await route.fulfill({
      json: {
        ...loginSuccess,
        data: {
          ...loginTokens,
          ...tenantOnlyContext,
          access_token: 'tenant-access',
          refresh_token: 'tenant-refresh',
        },
      },
    })
  })
  await page.goto('/login')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page).toHaveURL('/workspace')
  expect(body).toEqual({ tenant_id: '2001' })
  expect(authorization).toBe('Bearer e2e-access')
  const saved = JSON.parse(
    (await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey))!,
  )
  expect(saved.selectedWorkspaceId).toBe('tenant:2001')
  expect(saved.accessToken).toBe('tenant-access')
})

test('密码图标可切换显示与隐藏且不改变输入值或提交表单', async ({ page }) => {
  await page.goto('/login')
  const password = page.getByLabel('密码', { exact: true })
  const toggle = page.getByRole('button', { name: '显示密码', exact: true })
  if (await page.evaluate(() => matchMedia('(pointer: coarse)').matches)) {
    const box = await toggle.boundingBox()
    expect(box!.width).toBeGreaterThanOrEqual(44)
    expect(box!.height).toBeGreaterThanOrEqual(44)
  }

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
  await expect(page.getByLabel('用户名', { exact: true })).toBeFocused()
  await expect(page.locator('.login-errors')).toHaveCount(0)
  await expect(page.getByText('请检查以下')).toHaveCount(0)
  for (const [field, label] of [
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
  const username = page.getByLabel('用户名', { exact: true })
  await username.focus()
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

  await page.getByLabel('用户名', { exact: true }).fill('jade')
  const typed = await measure()
  expect(Math.abs(typed.iconCenterY! - typed.rootCenterY!)).toBeLessThanOrEqual(0.5)
  expect(Math.abs(typed.iconCenterY! - typed.inputCenterY!)).toBeLessThanOrEqual(0.5)
})

test('离开登录取消请求，迟到结果不创建会话，重新进入不保留密码', async ({ page }) => {
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route('**/api/v1/auth/login', async (route) => {
    await gate
    await route.fulfill({ json: loginSuccess }).catch(() => {})
  })
  await page.goto('/login?redirect=/tenants')
  await fillLogin(page)
  await page.getByRole('button', { name: '登录', exact: true }).click()
  await expect(page.getByRole('button', { name: '登录中' })).toBeDisabled()
  await page.goto('/login?redirect=/tenants?from=retry')
  release()
  expect(await page.evaluate((key) => sessionStorage.getItem(key), authSessionKey)).toBe(null)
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
