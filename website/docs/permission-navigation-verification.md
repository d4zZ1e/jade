# 权限导航与路由清单验证

## 实现范围

- 将工作空间页面收敛为 `src/router/navigation.ts` 的 `workspacePages` 单一清单：每个页面只声明一次 `name`、`path`、`title`、`icon`、说明、`scope`、可选 `permission`、`fullWidth` 与懒加载组件。`workspaceRoutes` 与主导航 `navigation` 均由该清单派生，`src/router/index.ts` 不再重复声明平台/租户业务路由。
- 主导航由 `navigationFor(scope, permissions)` 生成：先按 `scope` 过滤，再在存在权限码集合时按 `permission` 过滤。平台三个入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`；租户工作空间概览不要求权限码，任何租户成员均可见。
- 会话按工作空间缓存权限码（`permissions` 为工作空间 ID 到去重权限码数组的映射）：登录响应的权限码归属平台工作空间，`switch-tenant` 响应归属目标租户；切回平台不发送 `switch-tenant` 并直接恢复登录时缓存的平台权限码。切换租户响应未携带权限码时清除该租户旧缓存，响应移除的工作空间从缓存剔除；会话恢复校验缓存键必须属于 `workspaces` 且值为合法权限码数组，非法或旧单工作空间结构会清除会话。服务端未下发权限码时当前权限集合保持空缺，菜单保持按 `scope` 展示。
- `workspaceHomePath(scope, permissions)` 取当前空间首个可访问页面。路由守卫在已下发权限码且目标 `meta.permission` 未授予时替换导航到该首页；当首页同样不可访问（含空权限集合）时进入新增的 `/forbidden` 无访问权限页，避免重定向循环。`/forbidden` 与 404 不要求权限码。
- IAM 后端配套改动：`POST /api/v1/auth/login` 与 `POST /api/v1/auth/switch-tenant` 响应新增必填字符串数组 `permissions`。登录响应返回平台工作空间的有效平台域权限码（没有 active 平台角色时为空数组）；`switch-tenant` 返回目标租户工作空间的有效租户域权限码（不含 `platform:*`，无授权时为空数组）。权限码口径与 Casbin 授权求值一致：只统计 active 角色分配、active 角色、active `role_permissions`、active 权限、active 资源，且资源 `scope` 与工作空间一致，按字典序去重。
- `permissions` 是响应时点的菜单提示快照，不是授权凭证：刷新令牌只更换 Access Token，不重新下发权限码；权限变更在下一次登录或 `switch-tenant` 时反映，每次受保护请求仍由服务端实时授权。

## 已执行验证

website：

- `./node_modules/.bin/vue-tsc --noEmit -p tsconfig.json`：通过。
- `./node_modules/.bin/eslint . --max-warnings 0`：通过。
- `./node_modules/.bin/prettier . --check`：通过。
- `./node_modules/.bin/vite build`：通过；仅保留既有主 chunk 超过 500 kB 的提示。
- `./node_modules/.bin/vitest run`：19 个文件、446 项通过。覆盖清单与路由同源、按范围/权限码过滤、空权限集合、权限码校验与去重、按工作空间缓存与切回平台恢复、响应移除工作空间裁剪缓存、切回平台后的守卫过滤、租户概览不要求权限码、空权限进入 `/forbidden` 与无循环回退。
- `openspec validate --specs --strict`：7 项通过、0 失败。
- `git diff --check`：通过。

IAM：

- `cargo fmt --all --check`：通过。
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`：通过。
- `SQLX_OFFLINE=true DATABASE_URL=... cargo test --workspace --locked`：全部通过；其中 `auth` 集成测试 11 项（含新增 `auth_responses_carry_active_workspace_permission_codes`，覆盖平台权限码、租户权限码与停用角色后回落为空数组），`openapi` 集成测试 10 项。
- `openspec validate --specs --strict`：20 项通过。
- 未执行 `cargo sqlx prepare --workspace --check`（本机未安装 `sqlx` CLI）与 `python3 -m openapi_spec_validator api/openapi.yaml`（未安装 `openapi_spec_validator`）。本次权限码查询使用运行时 `sqlx::query_scalar`，不涉及 `.sqlx` 离线查询缓存；OpenAPI 字段与 schema 契约由 `api/tests/openapi.rs` 校验通过。

## 浏览器测试

`tests/e2e/permission-navigation.spec.ts` 使用新的按工作空间权限缓存结构播种会话，桌面与移动项目各 3 项共 6 项全部通过，覆盖：仅授予 `platform:user:read` 时平台菜单只剩用户管理且访问 `/tenants`、`/roles` 转到 `/users`；空权限集合进入 `/forbidden` 且主导航无入口；租户空权限集合仍展示工作空间概览并拒绝平台地址。本轮未重跑全量 e2e；上一轮全量 160 项为 152 项通过、5 项既有跳过、3 项既有失败（角色弹窗标题时序与 44px 子像素误差，与权限导航无关）。

本机未安装 Playwright 自带 Chromium，本轮与上一轮均使用临时配置指定系统 Google Chrome 运行，临时配置运行后已删除。需在安装 Playwright 浏览器的环境执行 `pnpm build && pnpm exec playwright test` 完成默认浏览器矩阵实测。

## 边界说明

浏览器与单元测试使用隔离会话与模拟接口，未在真实 IAM 服务进程上做前后端联调；IAM 的权限码计算、响应契约与权限码测试由后端集成测试覆盖。前端权限过滤只影响菜单可见性与页面直达，业务接口的授权始终由后端逐请求实时判定；`permissions` 快照过期或权限被回收时，后端接口仍然拒绝未授权访问，前端菜单在新一次登录或切换租户前可能保留旧入口提示。
