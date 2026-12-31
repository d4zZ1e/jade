# Tasks

以下复选框跟踪本变更的实施和验收进度。

## 1. 密码显隐控件

- [x] 1.1 对照 `design-system/jade-scaffold/MASTER.md` 的语义色、控件波纹与可访问性规则及 `design-system/jade-scaffold/pages/login.md` 的固定蓝白和 48px 输入框约束，在 `AppIcon.vue` 注册 `Eye`／`EyeOff`，在 `LoginForm.vue` 增加组件内 `showPassword`、`const togglePasswordVisibility = () => {}`、密码输入类型切换和无外框线的后缀图标按钮；验证：`pnpm typecheck`、`pnpm lint` 与组件单测通过。
- [x] 1.2 为按钮设置 `type="button"`、动态中文 `aria-label`、`aria-pressed`、`aria-controls`、鼠标保持输入焦点及 `busy` 同步禁用，保留密码值、自动填充属性和既有校验／提交路径；验证：登录组件与 Playwright 桌面、移动端用例覆盖点击、Enter、防误提交、忙碌禁用和值保留。

## 2. 验收与文档

- [x] 2.1 补充 `tests/unit/login-form.test.ts` 与 `tests/e2e/login.spec.ts`，验证默认遮挡、显示与隐藏切换、可访问名称、按压状态、密码值保持、无表单提交、忙碌禁用与移动端无溢出；验证：`pnpm test:unit`、登录页 Playwright 用例通过。
- [x] 2.2 同步 `design-system/jade-scaffold/pages/login.md`、`README.md` 与 `docs/login-verification.md` 的密码显隐说明和实际验收结果；验证：`pnpm format:check` 通过且文档描述与浏览器行为一致。

## 3. 集成验收

- [x] 3.1 执行 `pnpm lint`、`pnpm format:check`、`pnpm typecheck`、`pnpm test:unit`、`pnpm build` 与登录页 Playwright 回归，确认只修改 `website` 范围；验证：全部检查通过并记录结果。

## Workflow follow-up

- 按独立指令同步主规格、归档变更并提交推送。
