# api-contracts Specification

## Purpose

为客户端提供稳定、可机器识别且不暴露内部细节的 API 契约，使正常响应、参数错误和中间件异常具有一致语义。通过精确序列化与文档一致性，避免大整数、分页和部分更新中的兼容性问题。

## Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/tenants`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法 MUST 对应操作语义，成功响应的 HTTP 状态码 MUST 统一为 200（不再使用 201/202/204）；除经明确确认的原地契约替换外，破坏性变更须升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致：健康检查、认证、平台用户与凭据、平台租户生命周期、租户内成员、租户/平台角色、角色权限、平台用户角色分配、成员角色分配和只读权限目录端点；平台 MUST NOT 注册租户成员或租户角色的跨租户管理端点，不得提前注册未声明的资源写接口、菜单接口或其他 IAM CRUD。

#### Scenario: 成功响应和无内容
- **WHEN** 查询、创建、异步受理、更新、删除、撤销或角色分配等操作成功
- **THEN** 全部返回 HTTP 200 与统一成功信封，创建类接口可携带 Location，无返回数据的操作 data 为 null，空列表 data 为 []，分页列表保留顶层 pagination；不再返回 201/202/204

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 仅开放健康、认证、用户、凭据、租户生命周期、`/api/v1/tenant/overview`、`/api/v1/tenant/members`、`/api/v1/tenant/roles`、`/api/v1/tenant/permissions`、租户角色权限与成员角色关系，以及 `/api/v1/platform/resources`、`/api/v1/platform/permissions`、`/api/v1/platform/roles` 与平台用户角色关系；`/api/v1/tenants/{tenant_id}/members...`、`/api/v1/platform/tenants/{tenant_id}/...` 不注册（404），`platform:member:*` 不在权限目录中；资源目录不提供运行期写路由，菜单与按钮不进入授权 API

#### Scenario: 租户总览契约
- **WHEN** 检查 OpenAPI 与真实路由中的 `GET /api/v1/tenant/overview`
- **THEN** 该操作声明 `Tenant` 策略与 `iam:overview:read`，成功响应为统一成功信封与 19 字段 `TenantOverview` 白名单对象（含 `runtime_seconds`、成员/角色分项统计、可用权限数、成员角色分配数和角色权限授予数），不包含可写 `tenant_id` 或成员/角色明细数组，且 401/403/404/500 引用统一错误响应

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

### Requirement: DTO 序列化与校验
Request DTO、Response DTO、领域实体和 SQL Row MUST 分离，凭证模型不得直接返回。ID MUST 是合法正十进制字符串，时间 MUST 为 RFC3339 UTC，枚举为 snake_case；金额为十进制字符串或最小单位整数。字段 MUST 验证长度、范围、枚举和业务约束。

#### Scenario: 敏感字段和非法输入
- **WHEN** 对含凭证的数据库模型构造响应或收到超长/非法枚举字段
- **THEN** 响应仅含白名单 DTO 字段，非法输入在服务执行前拒绝

### Requirement: PATCH 三态
部分更新 MUST 区分缺失、不为空的实际值和显式 null；是否允许清空 MUST 由字段规则确定，不得将缺失与 null 合并。

#### Scenario: 三种更新
- **WHEN** 测试请求分别省略 name、提供 name:null、提供新值
- **THEN** 分别保持原值、按规则清空或拒绝、更新为新值

### Requirement: 分页排序
分页 MUST 默认 page=1、page_size=20，page_size 范围 1～100；排序字段和方向 MUST 使用白名单且稳定排序附加唯一 ID。offset MUST 检查溢出和上限；数据和 count MUST 使用相同租户条件。列表 MUST 返回 page、page_size、total、total_pages、has_next。

#### Scenario: 边界及稳定排序
- **WHEN** 请求零页、超大页码、未知排序，或多个记录具有相同排序值
- **THEN** 非法值返回字段校验错误，不溢出；合法查询以 ID 保持顺序稳定，total 仅统计当前租户的记录

### Requirement: OpenAPI 与 Header 契约
OpenAPI 3.1 MUST 覆盖全部实际路由、DTO、统一成功/错误信封、分页、安全分类与相关 Header；ID schema 必须为 string。文档 MUST 区分公共和受保护路由，标明平台与租户策略、权限、成员状态、显式 restore 语义以及健康探针的统一信封与 request_id；成功与错误响应均使用 `application/json`，成功 HTTP 状态固定 200，错误保留对应 HTTP 状态，401/405/429 等 Header 语义明确；生产 Swagger UI 关闭或独立鉴权，兼容性新增字段不得改变既有语义。文档 MUST NOT 声明 `X-Tenant-ID` 作为租户作用域输入，并 MUST 说明租户作用域来自 Access Token 声明。

#### Scenario: 文档一致性检查
- **WHEN** 对路由清单与 OpenAPI paths、方法、security、`x-route-policy`、`x-permission`、响应状态码、schema 与 Content-Type 进行验收
- **THEN** 无遗漏或虚构已实现业务路由，租户与成员响应仅含白名单字段，成功响应均为 200 统一信封，错误响应均为 ErrorEnvelope，不含 Problem Details schema；Authorization、Content-Type、Accept、Accept-Language、X-Request-ID、traceparent 的相关语义有明确说明

#### Scenario: 租户入口不接受作用域覆盖
- **WHEN** OpenAPI 或请求 DTO 描述 `/api/v1/tenant/members` 及其成员子资源
- **THEN** 输入 schema 不包含可写 `tenant_id`，文档说明服务端只读取已验证 `TenantContext`，列表使用统一分页 envelope，restore 不要求请求体

#### Scenario: 租户作用域来源在文档中唯一
- **WHEN** 检查 OpenAPI 的安全说明与租户路由描述
- **THEN** 明确租户作用域只来自 Access Token 声明，不存在 `X-Tenant-ID` 参数或等价的客户端作用域输入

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

### Requirement: 授权管理 API 资源与权限元数据
角色、权限目录和角色关系端点 MUST 声明精确的操作策略与 `namespace:resource:action` 权限码，响应只含白名单字段。列表 MUST 使用现有分页 envelope、稳定排序和租户作用域；角色响应 MUST 暴露正 `version`，PATCH 请求体与 DELETE 查询 MUST 携带当前 `version`，过期版本返回 412 `ROLE.VERSION_CONFLICT`。角色权限授予请求 MUST 使用必填非空 `permission_codes` 字符串数组而非单个权限字段，成功响应 MUST 返回与请求去重结果对应的权限数组。

#### Scenario: 授权管理路径与权限
- **WHEN** 检查 OpenAPI 与真实路由的 `x-route-policy`、`x-permission`
- **THEN** 租户角色读写分别声明 `iam:role:read`、`iam:role:create`、`iam:role:update`、`iam:role:delete`，授予/撤销声明 `iam:permission:grant`、`iam:permission:revoke`，成员角色分配声明 `iam:role:assign`；平台对应使用 `platform:role:read`、`platform:role:create`、`platform:role:update`、`platform:role:delete`、`platform:role:assign`、`platform:permission:read`、`platform:permission:grant`、`platform:permission:revoke`，目录读取使用 `iam:permission:read`、`platform:permission:read` 或 `platform:resource:read`

#### Scenario: 角色分页与冲突
- **WHEN** 租户分页查询角色、提交重复角色编码、过期版本或删除仍有成员分配的非系统角色
- **THEN** 列表只统计当前租户且排序稳定；冲突分别返回 409 `ROLE.CODE_CONFLICT`、412 `ROLE.VERSION_CONFLICT`、409 `ROLE.IN_USE`，不产生部分变更

### Requirement: 授权目录与关系错误语义
授权管理错误 MUST 使用统一错误响应信封与稳定字符串 code。缺少调用方权限返回 403 `AUTH.PERMISSION_DENIED`；其他租户或其他域的资源按不可见返回 404；尝试修改或删除系统角色返回 409 `ROLE.SYSTEM_PROTECTED`；尝试授予未注册、disabled、跨作用域或与角色域不匹配的权限 MUST 拒绝且不得泄露未授权目录细节。

#### Scenario: 跨租户角色或权限请求
- **WHEN** 租户 A 管理员读取、修改、删除、授予或分配租户 B 的角色 ID，或向本租户角色授予平台权限
- **THEN** 其他租户资源返回 404，跨域/不可分配权限返回 `PERMISSION.NOT_ASSIGNABLE` 或 403，B 数据与当前角色授权均不变

#### Scenario: 幂等与事务失败
- **WHEN** 重复授予同一权限、重复分配同一角色、重复撤销不存在的关系，或成功审计写入失败
- **THEN** 幂等关系操作返回稳定成功且不重复写入/重复成功审计；审计失败时整个业务变更回滚并返回脱敏错误

### Requirement: 统一登录、Workspace 模型与租户切换契约
统一登录请求 DTO MUST 只接受 `username` 与 password 并拒绝未知字段，MUST NOT 接受 `tenant_id`。登录响应 MUST 在 Token 字段外返回 `user`（`id`、`name`）、`workspaces`（`id`、`scope`、可选 `tenantId`、`name`）与 `defaultWorkspaceId`；PLATFORM 工作区仅来自 active 平台角色，TENANT 工作区仅来自 active 租户成员关系并按租户 ID 升序。OpenAPI MUST 声明 `POST /api/v1/auth/switch-tenant` 为 `Authenticated` 路由，请求只接受 `tenant_id`，成功响应同形并返回最新 Workspace 模型。刷新请求 DTO MUST 只接受 `refresh_token`，MUST NOT 接受租户标识；刷新签发的 Access Token MUST 沿用 Refresh Token 携带的租户作用域。

#### Scenario: 统一登录只接受用户名与密码
- **WHEN** 客户端提交含 `username` 与 password 的登录请求
- **THEN** 请求被接受并返回 Token 与 Workspace 模型；提交 `tenant_id` 或其他未知字段时返回 400 `COMMON.BAD_REQUEST`

#### Scenario: 切换租户请求与响应
- **WHEN** 已认证客户端提交 `{"tenant_id":"<snowflake-id>"}` 调用切换端点
- **THEN** 合法且成员关系有效时返回新的 Token 对与最新 Workspace 模型；`tenant_id` 格式非法或包含未知字段时返回 400 `COMMON.BAD_REQUEST`

#### Scenario: 刷新请求拒绝租户输入
- **WHEN** 客户端在刷新请求体中提交 `tenant_id` 或其他未知字段
- **THEN** 返回 400 `COMMON.BAD_REQUEST`，不签发 Access Token；刷新只在 Refresh Token 原携带租户作用域时沿用该作用域
