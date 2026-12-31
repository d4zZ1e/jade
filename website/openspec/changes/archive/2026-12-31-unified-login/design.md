# Design

## Context

接口契约来自 `../iam/api/openapi.yaml`：统一登录只接受 `username` 与密码，成功后在 Token 信息外返回 `auth_context`；切换租户使用需要 Bearer Access Token 的 `POST /api/v1/auth/switch-tenant`，提交目标 `tenant_id` 并返回同形的 Token 与上下文。UI 继续遵循 `design-system/jade-scaffold/MASTER.md` 与 `pages/login.md`，保留固定蓝白双栏、48px 输入框、行内校验、首错聚焦、密码显隐和现有动效。

## Goals / Non-Goals

**Goals:** 登录只需用户名和密码；登录后可靠识别并保存全部可切换租户、当前租户及平台管理员标识；支持在工作台安全切换租户；异常和竞态不破坏当前会话。

**Non-Goals:** 不在登录页选择租户，不由前端推导权限、租户列表或平台管理员资格，不增加登出接口、RBAC 页面或依赖，不修改 IAM 服务。

## Decisions

### 1. 统一登录表单与严格响应

- `LoginCredentials` 与 `LoginRequest` 删除租户字段，表单只渲染用户名和密码，校验、loading、禁用、首错聚焦与状态播报都只覆盖两个字段；用户名去首尾空白，密码原样提交。
- `submitLogin` 不再发送 `tenant_id`。`isAuthContext` 校验字符串 Snowflake ID、非空用户名、可空显示名称、布尔平台标识、空或字符串当前租户、无重复租户列表，以及当前租户必须属于列表；Token 字段与上下文任一无效均按异常响应处理。
- 新增 `switchTenant(tenantId)`，先校验 Snowflake 字符串，再提交唯一字段 `tenant_id` 并复用同一响应校验。

### 2. 会话状态与原子切换

- `useAuthStore` 持久化完整 `authContext`、Token 与到期时间，不再持久化单独的用户名或租户 ID；损坏或旧版存储安全回退为未登录。
- Store 暴露 `authContext`、`username`、`isPlatformAdmin`、`tenants`、`currentTenantId` 与 `currentTenant`，组件不直接解析存储。
- 租户切换使用当前 Access Token；成功响应通过会话版本检查后一次性替换 Access Token、Refresh Token、两个到期时间与最新上下文。失败向上抛出并保持原状态。
- 切换完成时递增版本并清理进行中的刷新引用，使迟到的旧租户刷新结果被丢弃；退出或新登录期间迟到的切换结果同样不能覆盖当前会话。

### 3. 工作台展示

- 存在会话且 `tenants` 非空时在顶栏显示租户菜单，选项使用服务端顺序，当前租户与切换中状态禁用；未选择时文案为“选择租户”。
- `is_platform_admin` 为真时显示“平台管理员”标识；不显示时不以用户名或 Token 内容推断资格。窄屏隐藏次要文字，仍保留具备中文可访问名称的租户入口。
- 切换请求进行中显示“切换中…”，防止重复选择；失败保留当前租户并在顶栏显示中文错误，成功后菜单标签立即使用新当前租户。

### 4. 测试与文档

- API 单测覆盖请求字段、上下文结构、重复或非法租户、切换请求与失败响应；Store 单测覆盖恢复、上下文读取、原子替换、失败保留及退出、登录、刷新、切换之间的版本竞态。
- 组件、路由与 HTTP 单测更新为双字段登录与新会话结构；Playwright 用例覆盖统一登录请求、平台标识、租户菜单与切换后的 Token／上下文持久化。
- 更新 README、`pages/login.md`、`MASTER.md`、验收记录与 `login-experience` 主规范。UI 结构与交互继续遵循既有设计基线，不引入新视觉 token。

## Risks / Trade-offs

- [认证上下文是登录时快照] → 后端在受保护路由实时校验；前端切换租户时使用响应中的最新上下文，角色或成员状态变化后可重新登录刷新展示。
- [切换与主动刷新并发] → 共用会话版本与进行中状态，切换成功后使旧刷新失效，失败则保持原会话。
- [本机无 Playwright 浏览器缓存] → 保留完整可复现用例与类型检查，在验收记录中明确未实际执行浏览器测试，不把用例存在当作浏览器通过。

## Migration Plan

旧版会话因缺少 `authContext` 在读取时自动失效并要求重新登录；接口与后端已同版本部署，无数据库迁移或环境变量变更。回退时恢复旧登录 DTO、会话字段和顶栏展示，并按旧契约对接 IAM。
