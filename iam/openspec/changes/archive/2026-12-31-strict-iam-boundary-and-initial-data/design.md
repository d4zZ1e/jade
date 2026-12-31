# Design

## Context

平台管理与租户自治采用分离模型：平台域为 `platform`，租户域为 `tenant:<tenant_id>`。平台管理员不自动获得任何租户成员资格或租户域授权；租户内部成员、角色与角色分配只在可信 `TenantContext` 下操作。

本次还修复初始数据迁移的版本兼容问题：既有 Docker 卷已应用预发布 `202612290002_initial_iam_data.sql`，若新镜像沿用同版本但更换内容与校验和，SQLx 会以 `VersionMismatch` 拒绝迁移。解决方案是保持已发布迁移不可变并以新版本升级旧卷。

## Goals / Non-Goals

**Goals:** 平台/租户权限严格分离；新库由 `initial_data.sql` 准备完整初始数据；旧 `202612290002` 卷安全原地升级并保留凭据与业务数据；所有失败保持脱敏且事务原子。

**Non-Goals:** 不新增跨租户管理入口，不提供平台角色向租户域授权的推导，不引入密码默认值，不修改既有六条可逆结构迁移，不删除或伪造 `_sqlx_migrations` 记录。

## Decisions

### 1. 严格平台/租户边界

- 移除 `platform:member` 资源及其 `read`/`write` 权限，`platform_admin` 平台模板授权从 19 项收敛为 17 项。
- 不注册 `/api/v1/tenants/{tenant_id}/members...` 或 `/api/v1/platform/tenants/{tenant_id}/...`，平台主体访问返回 404，不执行租户内部 SQL。
- 租户管理员、成员与角色分配只在 `tenant:<tenant_id>` 域通过可信 `TenantContext` 访问；平台管理员若需访问租户内部，必须拥有该租户 active 成员关系及租户域角色授权。
- 本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 成对使用，仅用于初始化新租户首个 active 成员与 `tenant_admin`，幂等且写 system 审计。

### 2. 可信初始数据源与冻结标识

- `migrations/initial_data.sql` 映射为版本 `202612310001`（Simple/up-only），由 `iam_database::MIGRATOR` 显式编入。
- 新库写入 `default` 租户、`platform.admin` 用户、9 个资源/27 个权限、`platform_admin` 17 项与 `tenant_admin` 10 项系统授权、初始平台角色分配、`default` active 成员关系及 `tenant_admin` 分配；不写 `user_credentials`。
- 初始数据使用 `seeds/initial-iam-ids.json` 冻结 Snowflake ID 与 UUID v7 Request ID，共 70 行业务/关系记录与 1 条 `iam.initialize`，合计 71 条 system 成功审计。
- `default` 成员关系是可信 SQL 显式准备的事实，不由平台角色推导，也不使平台管理员获得其他租户资格。

### 3. 旧卷兼容与迁移校验

- `MIGRATOR` 设置 `ignore_missing = true` 以允许既有预发布 `202612290002` 记录存在；`migrate_up` 预检与 `status_connection`/`verify_schema` 手动校验所有已应用版本。
- 仅当版本为 `202612290002` 且 SHA-384 校验和等于原始值 `31d55b14760737cceffc353bd13a11c34d658d3af040e9c72a9b44ac37ec0faa961b30950fb07e81fbc6962915111609` 时允许保留；其他未知版本或校验和不匹配一律拒绝。
- `initial_data.sql` 检测可信旧卷后原地升级：校验 `default`、`platform.admin`、`platform_admin`、`tenant_admin` 的固定旧 ID，确认旧 `platform:member` 权限未被非 `platform_admin` 角色引用后清理目录/授权，补写 `default` 成员与 `tenant_admin` 分配并追加 3 条审计；已有凭据、业务数据和历史审计保持不变。
- 旧卷 `migrate up` 重复执行幂等；不可逆 down 守卫仍拒绝跨越 `202612310001`。

### 4. 迁移工具与备份恢复

- `sqlx-cli migrate run` 直接扫描 `migrations/` 会因 `initial_data.sql` 无版本前缀而失败；完整迁移统一使用 `api-server migrate up`、镜像 `migrate up` 或 `iam_database::MIGRATOR`。
- `scripts/verify-initial-restore.py` 使用临时目录符号链接仅包含 `202612290001` 及之前的结构迁移，通过 `--source` 完成历史 fixture，再验证匹配镜像升级与不可逆 down 拒绝。

## Risks / Trade-offs

- [旧卷存在自定义角色引用 `platform:member`] → 迁移拒绝并整体回滚，避免静默删除业务授权；由运维调整后重试。
- [未知已应用版本被 `ignore_missing` 忽略] → 预检和状态检查显式拒绝除可信旧版本外的所有未知版本。
- [新库与旧卷 ID 不同] → 双方均满足 9/27 目录、17/10 授权与成员关系；冻结 ID 用于新库，旧卷保留既有合法 ID。
- [operator 已禁用/移除初始成员] → 迁移与 seed 不自动恢复运营状态，保持最小侵入。
