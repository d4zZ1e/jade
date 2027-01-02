# 租户成员模型与管理

租户成员保存在共享 Schema 的 `tenant_members` 中间关系表，不使用数据库外键指向 `tenants` 或 `users`。成员关系只保存标识、状态和时间，不复制 username、email 或展示名。

## 数据约束

- `id`：正 Snowflake `BIGINT` 主键，API 使用十进制字符串。
- `tenant_id`、`user_id`：非空正 Snowflake `BIGINT`；契约不提供改变任一字段的更新入口。
- `status`：仅允许 `active`、`disabled`、`removed`，新成员为 `active`。
- `created_at`/`updated_at`：UTC `TIMESTAMPTZ`；状态变化只更新 `status` 与 `updated_at`。

`tenant_members_tenant_user_key UNIQUE (tenant_id, user_id)` 保证同一用户在同一租户最多一条关系；`tenant_members_status_valid` 等 CHECK 拒绝非法状态和 ID；`tenant_members_tenant_status_id` 索引支持租户内按状态过滤和稳定分页。表没有指向 `tenants(id)` 或 `users(id)` 的外键；正常应用路径由 `api/src/member/service/use_cases.rs` 的用例编排在同一事务中按固定顺序调用 `tenant::tx::lock_existing` 与 `user::tx::lock_existing` 验证引用，再调用 `member::tx` 写入，唯一约束作为并发最终防线。用户、租户和成员均无物理删除路径，运行角色也没有两表的 DELETE、TRUNCATE 或 DDL 权限。

## 成员状态机

| 当前状态 | 请求 | 结果 |
|---|---|---|
| 无记录 | `POST members` | 新建 `active`，生成新成员 ID |
| `active` / `disabled` / `removed` | 再次 `POST members` | 409 `MEMBER.ALREADY_EXISTS`，不隐式恢复 |
| `active` | PATCH `disabled` 或 `removed` | 更新为目标状态并审计 |
| `disabled` | PATCH `active` 或 `removed` | 更新为目标状态并审计 |
| 任意状态 | PATCH 相同状态或空 `{}` | 200 幂等返回，不写入、不产生成功审计 |
| `removed` | PATCH `active` 或 `disabled` | 409 `MEMBER.INVALID_TRANSITION` |
| `removed` | `POST .../restore` | 恢复为 `active`，沿用原成员 ID 与 `created_at` |
| `active` / `disabled` | `POST .../restore` | 409 `MEMBER.INVALID_TRANSITION` |

状态转换在事务内锁定成员行后依据数据库当前状态判断。移除只把 `status` 改为 `removed`；重新加入必须先定位原记录并显式 restore，不能通过普通 PATCH 或再次 POST 绕过。没有成员 DELETE 端点，DELETE 请求返回 405。

## 服务接口

模块按读写拆分：`iam_api::MemberService` 提供本模块读取与上下文解析；`iam_api::MemberUseCases`（`api/src/member/service/use_cases.rs`）编排跨模块写事务、锁顺序与审计；`domain/` 定义成员模型与 `MemberRepository`，`infrastructure/` 实现仓储与 `member::tx` 事务片段，二者不跨模块公开。

- 租户入口：读取入口为 `MemberService` 的 `list_for_tenant`、`get_for_tenant`；写入入口为 `MemberUseCases` 的 `add_for_tenant`、`update_for_tenant`、`restore_for_tenant`。接收 `&TenantContext`，只从上下文读取 `tenant_id`、`member_id` 与用户身份，写入操作记录 `Tenant` actor。
- 可信装配夹具：`list_trusted`、`get_trusted`、`add_trusted`、`update_trusted`、`restore_trusted` 只供测试与本地可信 bootstrap 夹具按显式 `tenant_id` 直接访问服务层，不对应任何 HTTP 路由，也不由任何平台权限授予；它们与租户入口共享同一领域状态机与事务/审计语义。
- 上下文解析：`resolve_active(user_id, tenant_id) -> Result<SnowflakeId, MemberError>` 保留完整服务语义，先检查全局 User 为 active，再委托 `pub(crate) resolve_active_membership(user_id, tenant_id)`；后者只检查目标 Tenant 为 active 且 `(tenant_id, user_id)` 存在唯一 active 成员。两条入口任何失败均统一为 `MemberError::TenantAccessDenied`。生产 `JwtSecurityBackend` 在 `validate_user` 已完成 User 门禁后调用 `resolve_active_membership`，不重复查询 User。

`list_trusted` / `get_trusted` 等可信装配入口先确认目标租户存在，不存在返回 `TENANT.NOT_FOUND`；租户内列表只绑定可信 `TenantContext.tenant_id`。所有读取、计数、分页、更新与恢复 SQL 同时限定租户与成员 ID；成员属于其他租户或不存在的单资源请求统一返回 404 `MEMBER.NOT_FOUND`。排序白名单为 `status`、`created_at`、`updated_at`、`id`，默认并始终追加 `id` 作为最终稳定次序。

## 事务、并发与审计

创建、状态更新与 restore 在单一事务中执行业务写入与 `AuditService::record_success`，成功审计失败会使业务回滚。创建成员在同一事务中先锁定目标租户与全局用户；更新与 restore 先对 `tenant_id + member_id` 作用域内的成员行执行 `FOR UPDATE`，再重新检查状态。并发重复创建由唯一约束收敛为一个成功（另一个返回 `MEMBER.ALREADY_EXISTS`）；并发 restore 或状态转换被行锁串行化，后到请求基于最新已提交状态重新判断。

失败业务操作在回滚后通过独立事务记录失败审计，失败原因只使用固定枚举，不保存原始 SQL 或约束错误。租户入口审计 `actor_type` 为 `tenant`、`tenant_id` 来自 `TenantContext`、`actor_id` 为已验证用户 ID；可信装配夹具沿用平台 actor 记录目标 `tenant_id`；`seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 初始化首个成员与 `tenant_admin` 时使用 `actor_type = system`、`actor_id = null`、`tenant_id = 目标租户`。动作固定为 `member.create`、`member.update`、`member.restore`，payload 仅含白名单 `status`。

## HTTP 边界

平台 HTTP 接口不提供任何租户成员管理路由：`/api/v1/tenants/{tenant_id}/members` 及其 `/{member_id}`、`/{member_id}/restore` 未注册（404），`platform:member:*` 权限与模板授权已移除。平台管理员不能经 HTTP 为任意租户添加、禁用、移除或恢复成员，也不能分配租户角色。

租户内入口全部声明 `Tenant` 策略，按 Access Token → 令牌作用域提取 → 全局 User active → 租户作用域门禁 → active Tenant 与唯一 active Member → 可信 `TenantContext` → 主体限流 → 授权钩子 → Handler 的顺序执行：

| 方法 | 路径 | 权限 | 成功响应 |
|---|---|---|---|
| GET | `/api/v1/tenant/members` | `iam:member:read` | 200 分页列表 |
| POST | `/api/v1/tenant/members` | `iam:member:write` | 200、`Location` |
| GET | `/api/v1/tenant/members/{member_id}` | `iam:member:read` | 200 成员 |
| PATCH | `/api/v1/tenant/members/{member_id}` | `iam:member:write` | 200 成员 |
| POST | `/api/v1/tenant/members/{member_id}/restore` | `iam:member:write` | 200 成员 |

租户入口的查询、创建和更新 DTO 均 `deny_unknown_fields`，不接受客户端写入 `tenant_id`、`user_id` 修改或状态之外的批量字段；未知输入返回 400 `COMMON.BAD_REQUEST`。restore 无请求体，路径和 Header 中伪造的其他租户 ID 不会覆盖 `TenantContext`；错误作用域的成员 ID 返回 404。未认证返回 401 `AUTH.AUTHENTICATION_REQUIRED`；有效 Token 但全局 User 不存在或 disabled 时，`Tenant` 策略先返回 403 `TENANT.ACCESS_DENIED`，`Platform` 路由返回 403 `AUTH.PERMISSION_DENIED`。有效 Token 但缺少租户作用域时，`Tenant` 策略在成员查询之前返回 401 `AUTH.AUTHENTICATION_REQUIRED`；作用域指向的租户不存在或非 active、成员 disabled/removed/不存在返回 403 `TENANT.ACCESS_DENIED`。`X-Tenant-ID` 请求头已被移除并被忽略，携带该请求头不改变作用域，也不产生 400。授权拒绝返回 403 `AUTH.PERMISSION_DENIED`，且授权通过前不执行 Handler 或租户业务 SQL。租户入口仅在可信 `TenantContext` 的 `tenant:<tenant_id>` 域内授权，租户成员关系本身不授予权限，平台管理员也必须通过 active 成员门禁并在租户域拥有显式角色授权；缺少显式 allow、未注册/停用权限或跨域权限均拒绝。

稳定错误码包括 `MEMBER.NOT_FOUND`、`MEMBER.ALREADY_EXISTS`、`MEMBER.INVALID_TRANSITION`、`MEMBER.USER_NOT_FOUND`、`MEMBER.VALIDATION_FAILED` 与 `TENANT.NOT_FOUND`；租户/用户门禁统一为 `TENANT.ACCESS_DENIED`，授权拒绝为 `AUTH.PERMISSION_DENIED`。服务与 HTTP 契约由 `api/tests/members.rs`、`api/tests/isolation.rs` 验证；完整路径、schema 和策略见 `api/openapi.yaml`。

成员角色的列出、分配与取消只存在于租户入口 `/api/v1/tenant/members/{member_id}/roles`，分别使用 `iam:role:read` / `iam:role:assign`，由可信 `TenantContext` 限定租户域；平台没有跨租户成员角色端点。角色权限目录与租户角色管理见 [统一授权体系](authorization.md)。

新租户不自动产生成员或管理员。可信本地 `seed --tenant-admin-tenant-id <tenant_id> --tenant-admin-user-id <user_id>` 在租户与用户均为 active 时，幂等创建 active 成员并授予系统角色 `tenant_admin`；已存在 active 成员时复用并补齐角色关系，disabled/removed 成员不会被自动恢复，只记录失败审计。该 bootstrap 是本地可信初始化路径，不是 HTTP 接口，也不由平台角色权限推导。

相关约束与实现边界见 [统一授权体系](authorization.md)、[数据库与迁移](database.md)、[HTTP 安全机制](http-security.md)、[审计事件](audit.md) 与 [工程边界](architecture.md)。
