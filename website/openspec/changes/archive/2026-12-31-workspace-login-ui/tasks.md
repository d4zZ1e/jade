# Tasks

## 1. Workspace 模型与会话

- [x] 1.1 更新登录类型与认证 API，移除 `auth_context` 并严格校验 `user`、`workspaces`、`defaultWorkspaceId`、`PLATFORM`/`TENANT` 标识与 `switch-tenant` 响应；通过 `auth-api` 单测、类型检查与 ESLint 验证。
- [x] 1.2 重写 Pinia 认证会话为 Workspace 模型，实现多／单／零工作空间登录、单租户自动切换、平台本地选择、租户接口切换、原子替换、失败保留、取消清理与刷新／切换版本竞态；通过 `auth-store`、`http-auth` 单测验证。

## 2. 路由、界面与导航

- [x] 2.1 新增 `/workspaces` 选择页与 `/workspace` 租户工作空间概览，新增 `WorkspaceSwitcher` 放在桌面侧栏品牌标题下方与移动导航抽屉标题下方，支持下拉、静态、折叠、切换失败与空状态；参考 `MASTER.md`、`pages/login.md` 与 `pages/workspaces.md` 的布局、语义 token、波纹、响应式与可访问性规则；通过类型检查、构建与组件／E2E 用例验证。
- [x] 2.2 更新路由守卫与导航，按 `workspaceScope` 过滤菜单与页面访问，处理多工作空间选择、单工作空间补选、安全返回目标、范围不匹配回退与 404 入口；通过 `router-auth` 单测与导航／守卫／工作空间 E2E 用例验证。

## 3. 文档、归档与验证

- [x] 3.1 更新 README、设计基线、登录页覆盖，新增工作空间选择页覆盖与 Workspace 登录验收记录；通过 `pnpm format:check` 验证。
- [x] 3.2 同步 `login-experience` 与 `application-navigation` 主规范，并将本次 proposal、design、tasks 与增量规格归档；通过 `openspec validate --all --strict` 验证。
- [x] 3.3 执行 `pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit`（18 个文件、368 项）与 `pnpm build`；使用本机 Chrome 渠道执行 Playwright 完整套件（140 项：134 通过、5 跳过、1 项无关既有角色页移动端时序失败），限制与复现命令记录在验收文档。
