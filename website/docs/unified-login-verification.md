# Workspace 统一登录与切换验收记录

## 范围

本次适配 IAM 统一登录返回的 Workspace 模型：登录响应在 Token 字段外返回 `user`、`workspaces` 与 `defaultWorkspaceId`，前端按 `scope` 区分 `PLATFORM` 平台工作空间和 `TENANT` 租户工作空间。多个工作空间登录后进入 `/workspaces` 由用户明确选择，仅有一个工作空间时直接进入对应首页；登录后可在侧栏品牌标题下方和移动导航抽屉标题下方使用 Workspace 选择器切换。平台与租户工作空间显示不同主导航，平台工作空间提供租户／用户／角色管理，租户工作空间提供 `/workspace` 工作空间概览。

接口契约以 `../iam/api/openapi.yaml` 与 [IAM 认证文档](../../iam/docs/authentication.md) 为准；本轮仅修改 `website`，不修改 IAM 后端。`switch-tenant` 成功后以新 Access Token、Refresh Token、到期时间与最新 Workspace 模型原子替换当前标签页会话，失败保留原会话；切换到平台工作空间只更新本地选择，不请求切换接口。

## 已完成检查

- 静态检查：在 `website` 执行 `pnpm typecheck`、`pnpm lint`、`pnpm format:check` 通过；`pnpm build` 通过（`vite build` 产物正常生成，存在既有 chunk 体积提示）。
- 单元测试：`pnpm test:unit` 共 18 个测试文件、368 项通过，覆盖登录响应 Workspace 模型校验、单／多／零工作空间行为、单租户自动切换及异常清理、平台与租户选择、切换失败保留、刷新保留选择、旧模型存储清理、平台／租户菜单过滤、路由守卫与返回地址规则。
- 文档与规范：同步 `README.md`、`design-system/jade-scaffold/MASTER.md`、`pages/login.md`，新增 `pages/workspaces.md`；同步 `login-experience` 与 `application-navigation` 主规范，并将本次变更归档到 `openspec/changes/archive/2026-12-31-workspace-login-ui/`。

## 浏览器端到端验证

本机没有 Playwright 自带 Chromium 缓存，本次使用本机已安装的 Google Chrome 渠道（通过临时配置覆盖，执行后已移除）运行完整 Playwright 套件：

- 共 140 项：134 项通过、5 项按项目视口条件跳过、1 项失败。
- 新增或更新的登录、守卫、导航与 `workspaces.spec.ts` 用例在桌面与移动项目均通过，覆盖多工作空间进入选择页并保留返回目标、无工作空间空状态、平台与租户选择请求、单平台直接进入、单租户自动切换、侧栏标题下方选择器、移动抽屉、折叠状态与平台／租户菜单差异。
- 唯一失败为既有 `tests/e2e/roles.spec.ts:305` 移动端角色版本冲突用例，与本次 Workspace 改动无关：测试在版本冲突刷新后仍定位已切换为“启用角色”的旧“停用角色”弹窗断言 `alert`，单独重跑 3 次均复现相同时序问题，本次未修改该无关用例。

保留的复现命令：

```sh
cd website
pnpm exec playwright install chromium
pnpm build
pnpm test:e2e
```

## 未执行项与边界

- 未连接真实 IAM 后端做本轮浏览器联调；浏览器用例使用隔离的接口模拟与本地会话，契约字段和异常路径由单元测试覆盖。
- 未单独对所有断点、主题组合与手工键盘操作逐项执行人工验收；设计约束已写入基线与页面覆盖，自动化已覆盖桌面与 375px 移动视口的关键交互。实际权限、工作空间可见性与 Token 作用域仍以后端实时校验为准。

## 工作空间选择页复用登录双栏卡片

`/workspaces` 现抽取并复用登录页的 `LoginShell` 双栏卡片：左侧品牌简介保持原位，右栏在登录完成后直接以工作空间选择内容替换 `LoginForm`，退出登录位于右栏眉题行右侧，空状态、失败提示与列表交互保持不变。

- 静态检查与单测：`vue-tsc --noEmit`、`eslint . --max-warnings 0`、`prettier --check` 通过；`vitest run` 18 个文件、368 项通过；`vite build` 通过。
- 浏览器验证：使用本机 Chrome 渠道执行 `tests/e2e/login.spec.ts`、`tests/e2e/workspaces.spec.ts`、`tests/e2e/auth-guard.spec.ts`，桌面与 375px 移动视口共 52 项全部通过，并查看两端截图确认双栏布局与无横向溢出。
