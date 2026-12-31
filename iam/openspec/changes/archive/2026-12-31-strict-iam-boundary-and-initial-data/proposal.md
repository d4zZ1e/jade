# Proposal

## Why

平台治理与租户自治必须保持严格边界：平台管理员只能治理平台域资源，不能通过平台 HTTP 权限管理租户内部成员、租户角色或成员角色关系。同时 `migrations/initial_data.sql` 需要作为可信初始化数据源，一次性准备当前权限目录、系统角色、初始平台管理员、测试租户 `default` 及其显式成员关系，并兼容已经应用过预发布数据版本 `202612290002` 的既有数据库卷。

## What Changes

- 移除平台域 `platform:member:*` 权限与跨租户成员/租户角色管理能力，平台权限严格限定在全局用户与凭据、租户生命周期、平台角色/平台用户角色分配及只读资源权限目录。
- 初始用户 `platform.admin` 在可信 SQL 中显式加入 `default` 租户并分配 `tenant_admin`；该关系不来自平台角色推导，也不扩展到其他租户。新租户首个 active 成员与 `tenant_admin` 仅由本地可信 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 初始化。
- 以 `migrations/initial_data.sql`（版本 `202612310001`）作为新库唯一初始数据源，写入 9 个资源、27 个权限、`platform_admin` 17 项与 `tenant_admin` 10 项系统授权、初始平台管理员、`default` 租户、平台角色分配、初始租户成员关系与成员角色分配，共 71 条 system 成功审计且不写凭据。
- 对已应用预发布版本 `202612290002` 的旧卷，在严格校验原迁移校验和与可信主体后原地升级：清理旧版 `platform:member` 目录与模板授权、补写初始租户成员关系并保留已有凭据、业务数据与历史审计；未知版本、校验和不匹配或旧权限被自定义角色引用时拒绝迁移。
- 修复 `scripts/verify-initial-restore.py` 对无版本前缀数据文件的历史迁移路径，使用临时 `--source` 目录仅加载六条可逆结构迁移。

## Capabilities

### New Capabilities

- 无新增 capability；本次变更收敛既有平台治理、租户自治与初始化能力边界。

### Modified Capabilities

- `api-contracts`：明确平台路由只处理平台域资源，跨租户成员与租户角色管理端点不存在。
- `authorization-administration`：平台角色不管理租户内部；新租户管理员由本地可信 seed 建立并写 system 审计。
- `authorization-catalog`：可信 SQL 目录收敛为 9 个资源/27 个权限，后续下线定义由 seed 停用并回收模板授权。
- `authorization-model`：初始 `default` 成员关系是独立初始化事实，不由平台角色推导。
- `database-isolation`：平台 SQL 只操作平台域表，不访问租户内部成员与角色数据。
- `database-migrations`：初始数据版本升级到 `202612310001`，允许旧 `202612290002` 校验后原地升级并拒绝未知版本。
- `iam-initialization`：可信初始数据集合、旧卷原地升级、初始成员关系与身份冲突边界。
- `observability-audit`：SQL 初始化与本地租户管理员引导审计归属、成功事务与脱敏边界。
- `resource-authorization`：平台与租户资源边界分离，平台不提供跨租户租户内部入口。
- `tenant-management`：平台租户生命周期接口不包含成员或角色内部管理。
- `tenant-membership`：租户单入口与平台边界、本地可信租户管理员引导。

## Impact

- `migrations/initial_data.sql`、`crates/database`、`api/src`、`crates/cli`、迁移与 HTTP 测试。
- `README.md`、`docs/*.md`、`seeds/*`、`scripts/verify-initial-restore.py`。
- 既有六条可逆结构迁移内容与校验和不变；`202612290002` 旧记录作为受校验兼容记录保留并由 `202612310001` 升级。
