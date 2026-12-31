# Spec Delta

## MODIFIED Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/tenants`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法 MUST 对应操作语义，成功响应的 HTTP 状态码 MUST 统一为 200（不再使用 201/202/204）；除经明确确认的原地契约替换外，破坏性变更须升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致：健康检查、认证、平台用户与凭据、平台租户生命周期、租户内成员、租户/平台角色、角色权限、平台用户角色分配、成员角色分配和只读权限目录端点；平台 MUST NOT 注册租户成员或租户角色的跨租户管理端点，不得提前注册未声明的资源写接口、菜单接口或其他 IAM CRUD。

#### Scenario: 成功响应和无内容
- **WHEN** 查询、创建、异步受理、更新、删除、撤销或角色分配等操作成功
- **THEN** 全部返回 HTTP 200 与统一成功信封，创建类接口可携带 Location，无返回数据的操作 data 为 null，空列表 data 为 []，分页列表保留顶层 pagination；不再返回 201/202/204

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 仅开放健康、认证、用户、凭据、租户生命周期、`/api/v1/tenant/members`、`/api/v1/tenant/roles`、`/api/v1/tenant/permissions`、租户角色权限与成员角色关系，以及 `/api/v1/platform/resources`、`/api/v1/platform/permissions`、`/api/v1/platform/roles` 与平台用户角色关系；`/api/v1/tenants/{tenant_id}/members...`、`/api/v1/platform/tenants/{tenant_id}/...` 不注册（404），`platform:member:*` 不在权限目录中；资源目录不提供运行期写路由，菜单与按钮不进入授权 API

### Requirement: 租户隔离错误与 Header 契约
OpenAPI 与错误契约 MUST 明确：Token 无效、过期或缺少租户作用域返回 401 `AUTH.AUTHENTICATION_REQUIRED`；有效 Token 后先校验 User，`Tenant` 策略下 User 门禁失败返回 403 `TENANT.ACCESS_DENIED`，其他策略返回 403 `AUTH.PERMISSION_DENIED`；令牌携带的租户不存在或非 active、成员非 active 返回 403 `TENANT.ACCESS_DENIED`；授权失败返回 403 `AUTH.PERMISSION_DENIED`。系统 MUST NOT 因 `X-Tenant-ID` 格式非法返回 400 `COMMON.BAD_REQUEST`，该 Header MUST NOT 出现在允许 Header 列表中。

#### Scenario: Tenant 策略错误优先级
- **WHEN** 客户端依次以无效 Token、缺少租户作用域的有效 Token、已禁用用户的有效 Token、令牌租户不可用、授权拒绝发起 `Tenant` 策略请求
- **THEN** 分别返回 401 `AUTH.AUTHENTICATION_REQUIRED`、401 `AUTH.AUTHENTICATION_REQUIRED`、403 `TENANT.ACCESS_DENIED`、403 `TENANT.ACCESS_DENIED`、403 `AUTH.PERMISSION_DENIED`，且均在 Handler 与业务 SQL 前完成拒绝

#### Scenario: 非租户策略忽略选择 Header
- **WHEN** 客户端向任意策略路由携带 `X-Tenant-ID` Header
- **THEN** 不因该 Header 返回 400，不构造或改变 `TenantContext`；`Platform` 路由不接收目标租户，只处理平台域资源

#### Scenario: 文档与实现一致
- **WHEN** 检查 OpenAPI 的安全说明以及 HTTP 安全文档
- **THEN** 均声明 Token 验证、作用域提取、User/Tenant/Member 校验的先后顺序、对应错误和授权通过前无业务 SQL 的边界
