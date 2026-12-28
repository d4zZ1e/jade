# Proposal

## Why

当前系统已有全局用户和 JWT 登录，但生产模型中没有租户、租户成员及成员解析实现，`Tenant` 策略路由只能默认拒绝。需要以共享 Schema 建立租户与成员生命周期，并把有效成员关系接入可信 `TenantContext`，同时保留全局用户、移除历史和严格隔离边界。

## What Changes

- 新增共享 Schema 的 `tenants` 与 `tenant_members` 中间关系表；`tenants.id` 标识租户，租户归属数据以非空 `tenant_id` 区分，不采用独立 Schema 或物理数据库隔离。
- `tenant_members` 不建立数据库外键，使用 `(tenant_id, user_id)` 唯一约束、正 Snowflake ID、状态 CHECK 和参数化查询保证成员关系唯一与可追踪；用户存在性和租户存在性由同一应用事务验证。
- 租户具有唯一不可变 `code`、`name`、`active`/`disabled` 状态与时间戳，仅提供平台管理 API；不提供硬删除，停用租户不删除成员。
- 成员状态仅允许 `active`、`disabled`、`removed`。新增成员为 `active`；禁用、恢复启用和移除均保留原记录；`removed` 不能通过普通 PATCH 恢复，必须调用显式 restore 操作，沿用原成员 ID，禁止新建重复关系。
- 成员管理同时支持平台显式租户目标和租户内可信上下文两种入口；平台入口用于初始开通和支持操作，租户入口只从已验证 `TenantContext` 取得 `tenant_id`，不接受请求体或 Header 覆盖。
- Access Token 认证成功后，生产 `JwtSecurityBackend` 从数据库验证用户、租户和成员均为 `active`，再由既有安全编排构造不可伪造的 `TenantContext`；禁用或移除成员、禁用租户及禁用全局用户均不能建立租户上下文。
- 成员存储、列表、计数、更新和 restore 全部以租户为边界；跨租户成员 ID 统一按 404 处理，批量操作不产生部分越权写入，平台跨租户入口使用独立 `Platform` 策略与权限。
- 租户与成员变更在成功审计同一事务中提交，失败审计在回滚后独立记录；不把用户名、邮箱或成员展示资料写入审计 payload。
- 更新 `api-contracts`、`database-isolation`、`request-security` 的阶段限制与隔离契约，增加 OpenAPI、迁移、最小 DML 权限、集成测试和运维文档。

不在本次范围：角色与权限授予模型、邀请流程、租户删除、用户硬删除、成员资料副本、独立租户 Schema、RLS、唯一成员组织归属规则变更、让普通登录令牌自动获得平台或租户权限。新增具名权限仍由独立授权结果决定，未实现授权前生产环境继续默认拒绝。

## Capabilities

### New Capabilities

- `tenant-management`: 共享 Schema 租户目录、唯一编码、启停生命周期、平台查询与更新契约。
- `tenant-membership`: 无外键成员关系表、`active`/`disabled`/`removed` 状态机、唯一约束、显式恢复与成员 ID 复用、平台及租户内管理契约。

### Modified Capabilities

- `api-contracts`: 开放已文档化的平台租户、平台成员和租户内成员端点，并定义分页、DTO、错误、不可删除及权限声明。
- `database-isolation`: 增加共享 Schema 租户数据约束；将“租户数据必须使用复合外键”调整为成员关系明确禁止外键但必须由应用事务验证引用完整性。
- `request-security`: 将有效租户、全局用户和 active 成员解析接入生产 `Tenant` 策略，保持 `X-Tenant-ID` 仅是不受信任的选择输入。

## Impact

- 代码：`api/src/tenant/`、`api/src/member/`、`api/src/auth/security.rs`、`api/src/router.rs`、`api/src/state.rs`、`api/src/audit/`、`api/src/lib.rs`；`crates/core` 与 `crates/http` 仅在有明确通用缺口时做最小调整，不引入 IAM 业务规则。
- 数据库：新增一对可逆迁移，创建 `tenants`、`tenant_members`、约束和最小运行权限；不修改已发布迁移，不增加外键。
- API 与文档：更新 `api/openapi.yaml`、路由策略与权限测试、租户/成员/数据库/HTTP 安全文档。
- 依赖与兼容性：不预期新增运行时依赖；现有用户、凭据、登录、刷新和平台用户接口保持兼容。
