# Spec Delta

## MODIFIED Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/tenants`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法与状态 MUST 对应操作语义，破坏性变更升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致；除既有健康检查、认证、平台用户与凭据、平台租户与成员、租户内成员端点外，本次仅新增租户/平台角色、角色权限、成员/用户角色分配和只读权限目录端点，不得提前注册未声明的资源写接口、菜单接口或其他 IAM CRUD。

#### Scenario: 成功响应和无内容
- **WHEN** 测试路由返回查询、创建、异步受理或删除成功
- **THEN** 分别使用 200、201、202、204，201 可带 Location，204 不含 JSON body；普通成功格式为 data 与 request_id，空列表 data 为 []

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 除既有健康、认证、用户、凭据、租户与成员端点外，仅新增 `/api/v1/tenant/roles`、`/api/v1/tenant/permissions`、租户角色权限与成员角色关系，以及 `/api/v1/platform/resources`、`/api/v1/platform/permissions`、`/api/v1/platform/roles`、平台用户角色关系与带显式 `tenant_id` 的平台租户角色读取/成员角色分配端点；资源目录不提供运行期写路由，菜单与按钮不进入授权 API

## ADDED Requirements

### Requirement: 授权管理 API 资源与权限元数据
角色、权限目录和角色关系端点 MUST 声明精确的操作策略与 `namespace:resource:action` 权限码，响应只含白名单字段。列表 MUST 使用现有分页 envelope、稳定排序和租户作用域；角色响应 MUST 暴露正 `version`，PATCH 请求体与 DELETE 查询 MUST 携带当前 `version`，过期版本返回 412 `ROLE.VERSION_CONFLICT`。

#### Scenario: 授权管理路径与权限
- **WHEN** 检查 OpenAPI 与真实路由的 `x-route-policy`、`x-permission`
- **THEN** 租户角色读写分别声明 `iam:role:read`、`iam:role:create`、`iam:role:update`、`iam:role:delete`，授予/撤销声明 `iam:permission:grant`、`iam:permission:revoke`，成员角色分配声明 `iam:role:assign`；平台对应使用 `platform:role:read`、`platform:role:create`、`platform:role:update`、`platform:role:delete`、`platform:role:assign`、`platform:permission:read`、`platform:permission:grant`、`platform:permission:revoke`，目录读取使用 `iam:permission:read`、`platform:permission:read` 或 `platform:resource:read`

#### Scenario: 角色分页与冲突
- **WHEN** 租户分页查询角色、提交重复角色编码、过期版本或删除仍有成员分配的非系统角色
- **THEN** 列表只统计当前租户且排序稳定；冲突分别返回 409 `ROLE.CODE_CONFLICT`、412 `ROLE.VERSION_CONFLICT`、409 `ROLE.IN_USE`，不产生部分变更

### Requirement: 授权目录与关系错误语义
授权管理错误 MUST 使用统一 Problem Details 与稳定 code。缺少调用方权限返回 403 `AUTH.PERMISSION_DENIED`；其他租户或其他域的资源按不可见返回 404；尝试修改或删除系统角色返回 409 `ROLE.SYSTEM_PROTECTED`；尝试授予未注册、disabled、跨作用域或与角色域不匹配的权限 MUST 拒绝且不得泄露未授权目录细节。

#### Scenario: 跨租户角色或权限请求
- **WHEN** 租户 A 管理员读取、修改、删除、授予或分配租户 B 的角色 ID，或向本租户角色授予平台权限
- **THEN** 其他租户资源返回 404，跨域/不可分配权限返回 `PERMISSION.NOT_ASSIGNABLE` 或 403，B 数据与当前角色授权均不变

#### Scenario: 幂等与事务失败
- **WHEN** 重复授予同一权限、重复分配同一角色、重复撤销不存在的关系，或成功审计写入失败
- **THEN** 幂等关系操作返回稳定成功且不重复写入/重复成功审计；审计失败时整个业务变更回滚并返回脱敏错误
