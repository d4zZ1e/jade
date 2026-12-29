# Spec Delta

## MODIFIED Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/tenants`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法 MUST 对应操作语义，成功响应的 HTTP 状态码 MUST 统一为 200（不再使用 201/202/204）；除经明确确认的原地契约替换外，破坏性变更须升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致；除既有健康检查、认证、平台用户与凭据、平台租户与成员、租户内成员端点外，本次仅新增租户/平台角色、角色权限、成员/用户角色分配和只读权限目录端点，不得提前注册未声明的资源写接口、菜单接口或其他 IAM CRUD。

#### Scenario: 成功响应和无内容
- **WHEN** 查询、创建、异步受理、更新、删除、撤销或角色分配等操作成功
- **THEN** 全部返回 HTTP 200 与统一成功信封，创建类接口可携带 Location，无返回数据的操作 data 为 null，空列表 data 为 []，分页列表保留顶层 pagination；不再返回 201/202/204

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 除既有健康、认证、用户、凭据、租户与成员端点外，仅新增 `/api/v1/tenant/roles`、`/api/v1/tenant/permissions`、租户角色权限与成员角色关系，以及 `/api/v1/platform/resources`、`/api/v1/platform/permissions`、`/api/v1/platform/roles`、平台用户角色关系与带显式 `tenant_id` 的平台租户角色读取/成员角色分配端点；资源目录不提供运行期写路由，菜单与按钮不进入授权 API

### Requirement: OpenAPI 与 Header 契约
OpenAPI 3.1 MUST 覆盖全部实际路由、DTO、统一成功/错误信封、分页、安全分类与相关 Header；ID schema 必须为 string。文档 MUST 区分公共和受保护路由，标明平台与租户策略、权限、成员状态、显式 restore 语义以及健康探针的统一信封与 request_id；成功与错误响应均使用 `application/json`，成功 HTTP 状态固定 200，错误保留对应 HTTP 状态，401/405/429 等 Header 语义明确；生产 Swagger UI 关闭或独立鉴权，兼容性新增字段不得改变既有语义。

#### Scenario: 文档一致性检查
- **WHEN** 对路由清单与 OpenAPI paths、方法、security、`x-route-policy`、`x-permission`、响应状态码、schema 与 Content-Type 进行验收
- **THEN** 无遗漏或虚构已实现业务路由，租户与成员响应仅含白名单字段，成功响应均为 200 统一信封，错误响应均为 ErrorEnvelope，不含 Problem Details schema；Authorization、Content-Type、Accept、Accept-Language、X-Request-ID、X-Tenant-ID、traceparent 的相关语义有明确说明

#### Scenario: 租户入口不接受作用域覆盖
- **WHEN** OpenAPI 或请求 DTO 描述 `/api/v1/tenant/members` 及其成员子资源
- **THEN** 输入 schema 不包含可写 `tenant_id`，文档说明服务端只读取已验证 `TenantContext`，列表使用统一分页 envelope，restore 不要求请求体

### Requirement: 授权目录与关系错误语义
授权管理错误 MUST 使用统一错误响应信封与稳定字符串 code。缺少调用方权限返回 403 `AUTH.PERMISSION_DENIED`；其他租户或其他域的资源按不可见返回 404；尝试修改或删除系统角色返回 409 `ROLE.SYSTEM_PROTECTED`；尝试授予未注册、disabled、跨作用域或与角色域不匹配的权限 MUST 拒绝且不得泄露未授权目录细节。

#### Scenario: 跨租户角色或权限请求
- **WHEN** 租户 A 管理员读取、修改、删除、授予或分配租户 B 的角色 ID，或向本租户角色授予平台权限
- **THEN** 其他租户资源返回 404，跨域/不可分配权限返回 `PERMISSION.NOT_ASSIGNABLE` 或 403，B 数据与当前角色授权均不变

#### Scenario: 幂等与事务失败
- **WHEN** 重复授予同一权限、重复分配同一角色、重复撤销不存在的关系，或成功审计写入失败
- **THEN** 幂等关系操作返回稳定成功且不重复写入/重复成功审计；审计失败时整个业务变更回滚并返回脱敏错误

## ADDED Requirements

### Requirement: 统一成功响应信封
全部成功响应 MUST 使用 `application/json` 与统一信封 `{"code": 200, "message": "success", "data": ..., "request_id": "<uuid-v7>"}`，并将 HTTP 状态码固定为 200；`code` 为整数 200，`message` 固定为 `success`，`request_id` 为服务端生成的 UUID v7 且与 `x-request-id` Header 一致。创建类接口可保留 `Location`；无数据的成功操作 `data` 为 `null`；分页列表在顶层保留 `pagination` 字段。

#### Scenario: 成功信封统一
- **WHEN** 任意业务端点或健康探针成功返回
- **THEN** HTTP 状态为 200，Content-Type 为 `application/json`，响应体仅包含 code、message、data、request_id（分页列表可额外含 pagination），且 code 为 200、message 为 success、request_id 与 x-request-id 一致

#### Scenario: 无数据与分页数据
- **WHEN** 删除、撤销、分配或取消关系等无数据操作成功，或分页列表为空/非空
- **THEN** 无数据操作的 data 为 null 且仍使用成功信封；空列表 data 为 []，分页列表的 data 为数组并携带顶层 pagination 的 page、page_size、total、total_pages、has_next

### Requirement: 统一错误响应
全部错误响应 MUST 使用 `application/json` 与统一信封 `{"code": "<MODULE.ERROR_NAME>", "message": "<简短英文描述>", "data": null, "request_id": "<uuid-v7>"}`，不得返回 Problem Details 的 `type`、`title`、`status`、`detail` 或字段级 `errors`。错误码沿用现有稳定字符串业务码，HTTP 错误状态码保持对应语义；401 携带 `WWW-Authenticate`，405 保留 `Allow`，429 携带 `Retry-After`。

#### Scenario: 错误信封与 Header
- **WHEN** Json/Query/Path 提取拒绝、未知路由、方法错误、未认证、无权限、资源不存在、冲突、校验失败、限流、内部错误或超时发生
- **THEN** 均返回对应 HTTP 错误状态（400/401/403/404/405/409/412/413/415/422/429/500/503/504）与仅含 code、message、data、request_id 四字段的 JSON，data 为 null，request_id 与 x-request-id 一致，保留 401/405/429 所需 Header，且不再使用 application/problem+json

#### Scenario: 简短错误消息与详情隔离
- **WHEN** 请求触发字段校验失败、冲突、内部错误或其他业务错误
- **THEN** message 仅使用现有简短英文描述，响应不包含字段 errors、数据库错误、连接串、密码、Token、堆栈或调试细节；详细字段校验错误与错误原因仅记录到带 request_id 的日志

#### Scenario: 数据库错误映射
- **WHEN** 出现已知唯一约束 23505、外键约束 23503、连接不可用或未知数据库错误
- **THEN** 按已登记约束转换稳定冲突/校验错误，连接故障可为 503，未知错误为通用 500，不按客户端可控原文判断错误，且响应只返回简短错误信封

## REMOVED Requirements

### Requirement: 统一 Problem Details
**Reason**: 客户端需要统一、精简的响应信封；Problem Details 的 `type`、`title`、`status`、`detail` 与 `errors` 字段过于详细，现改为统一错误响应信封，并将详细错误写入结构化日志。
**Migration**: 客户端改用 HTTP 状态码与响应体 `code`、`message`、`data: null`、`request_id` 判断和处理错误；字段级校验错误与内部错误原因通过服务端日志按 `request_id` 关联。OpenAPI 与契约测试移除 `Problem`、`HealthProblem`、`FieldError` 响应 schema 及 `application/problem+json`。
