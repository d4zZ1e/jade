# 角色管理验证

## 实现范围

新增 `/roles` 角色管理页、`角色管理`导航入口、平台角色 API 封装、请求生命周期 composable、创建／编辑表单与启停／删除确认弹窗。接口按 `../iam/api/openapi.yaml` 接入平台域 `GET /api/v1/platform/roles`、`POST /api/v1/platform/roles`、`GET/PATCH /api/v1/platform/roles/{role_id}` 与 `DELETE /api/v1/platform/roles/{role_id}?version=`，复用现有 Axios、令牌刷新、登录守卫及租户／用户页的紧凑双卡片管理布局，没有新增依赖。页面覆盖状态筛选、服务端分页、创建、编辑（携带乐观锁 `version`）、启停与删除；系统角色只展示受保护提示，不提供写操作。启停或删除遇 `ROLE.VERSION_CONFLICT` 时保留弹窗，刷新列表后把确认目标同步为最新状态与版本再重试；编辑遇版本冲突时保留输入并提示关闭后重新打开加载最新内容。

## 已执行验证

- `pnpm typecheck`：通过。
- `pnpm lint`：通过，零警告。
- `pnpm format:check`：通过。
- `pnpm build`：通过；Vite 构建仅保留既有主 chunk 超过 500 kB 的提示。
- `pnpm test:unit`：18 个文件、325 项通过。新增角色 API 契约（严格响应校验、输入规范化、描述清空与错误映射）、生命周期 composable（分页／筛选／详情／写入互斥／版本冲突刷新与目标同步／占用与系统角色错误／卸载取消）、角色表单组件与 jsdom 视图测试。
- 归档前 `openspec validate add-role-management --strict`：通过。
- 归档同步后 `openspec validate --specs --strict`：7 项通过、0 失败；新增主规格 `openspec/specs/role-management/spec.md`，并更新 `openspec/specs/application-navigation/spec.md`。
- 归档后 `openspec validate --archived --strict`：11 项通过、0 失败，包含 `2026-12-31-add-role-management`。
- `git diff --check`：通过。

## 浏览器测试

已补充 `tests/e2e/roles.spec.ts`（10 项），并更新导航与设置抽屉测试中的主导航入口数量预期。用例覆盖创建、编辑、启停与删除完整闭环，字段校验与编码冲突保留输入重试，服务端分页、每页数量、状态筛选与筛选内启停，系统角色只读，列表权限错误与空状态，详情与更新失败重试，启停版本冲突后刷新列表并同步目标再重试，删除被占用后解除并重试，键盘开关弹窗与焦点恢复，以及各视口、浅深主题和减少动态效果下的双卡片布局与局部横向滚动。

本次执行 `pnpm exec playwright test tests/e2e/roles.spec.ts` 时，本机沙箱禁止 `vite preview` 监听 `127.0.0.1:4173`（`EPERM`）；申请提升权限因自动审批配额限制未获执行。因此浏览器用例已编写但**尚未在本环境实际运行**，需在允许启动预览服务的环境执行 `pnpm build && pnpm exec playwright test tests/e2e/roles.spec.ts tests/e2e/navigation.spec.ts tests/e2e/settings-drawer.spec.ts` 后补充实测结果，不应将本记录视为浏览器验收已通过。

## 边界说明

浏览器自动测试使用隔离接口数据，不访问真实 IAM 读写接口；尚未在真实服务上验证角色创建、更新、启停、删除、版本冲突、系统角色保护、`ROLE.IN_USE` 占用约束与 403 权限拒绝。本页仅管理平台域角色（`tenant_id` 为 `null`），不包含租户作用域角色、角色权限授予／撤销、成员或平台用户角色分配入口，这些能力超出本次页面范围。
