# Tasks

## 1. 认证卡片外壳

- [x] 1.1 抽取 `LoginShell` 承载品牌简介、蓝白双栏卡片、固定浅色背景、跳转主内容链接、响应式与减少动态效果规则；登录页与 `/workspaces` 共用该外壳，新增普通函数使用 const 箭头函数；通过类型检查、ESLint、Prettier 与构建验证。
- [x] 1.2 调整工作空间选择页在外壳右栏展示标题、账号说明、退出登录、工作空间列表、空状态与错误提示，保持左栏简介原位且登录完成后不渲染登录表单；通过 `vitest` 表单／页面单测及 `login.spec.ts`、`workspaces.spec.ts` 验证。

## 2. 测试与文档

- [x] 2.1 更新登录与工作空间选择端到端用例，断言共用双栏卡片与简介可见、右栏无登录输入框，并回归多工作空间选择、返回目标、空状态、租户切换与移动视口；使用本机 Chrome 运行登录、工作空间与守卫相关用例共 52 项通过。
- [x] 2.2 同步 `README.md`、`design-system/jade-scaffold/MASTER.md`、`pages/login.md`、`pages/workspaces.md` 与 `docs/unified-login-verification.md`，记录实际验证结果与限制；通过 Prettier 与文档检查。

## 3. 集成验证

- [x] 3.1 执行 `vue-tsc --noEmit`、`eslint . --max-warnings 0`、Prettier 检查、`vitest run`（18 个文件、409 项通过）与 `vite build`，并通过 `git diff --check` 检查补丁格式。
