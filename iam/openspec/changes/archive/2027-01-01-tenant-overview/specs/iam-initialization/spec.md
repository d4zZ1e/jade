# Spec Delta

## MODIFIED Requirements

### Requirement: 可信初始生产数据集合
首次数据迁移 MUST 执行 `migrations/initial_data.sql`（迁移版本 `202612310001`），创建 active 租户 `default`、active 全局用户 `platform.admin`、其 `platform_admin` 角色分配、`default` 的 active 成员关系与 `tenant_admin` 分配，以及发布基线的 9 个资源、27 个权限、`platform_admin` 17 项与 `tenant_admin` 10 项系统权限。版本 `202701010001` MUST 随后新增 `iam:overview` 资源与 `iam:overview:read` 权限并授予全部既有 `tenant_admin`。已发布数据 SQL MUST NOT 随代码修改重写，后续变更通过可信 `seed` 或新版本迁移交付。初始用户邮箱 MUST 为非投递占位值 `platform.admin@iam.invalid`；权限 MUST 不含通配符或跨域授予。

#### Scenario: 空业务库完成全部迁移
- **WHEN** 对新数据库成功执行 migrate up
- **THEN** 存在初始租户、初始用户、完整迁移后的 10 个资源/28 个权限、两个系统角色及 17/11 项明确授权、平台角色分配、`default` 的 active 成员关系和 `tenant_admin` 分配；目录数据无须额外 seed 才可查询，但初始账号设置密码后才可登录；`user_credentials` 为空

### Requirement: 预发布初始化版本原地升级
已应用预发布版本 `202612290002` 的既有库 MUST 在严格校验原迁移校验和与可信旧主体后由 `202612310001` 原地升级。升级 MUST 清理旧版 `platform:member` 目录与模板授权，并补写 `default` 租户的初始成员关系与 `tenant_admin` 分配，同时保留已有凭据、业务数据与历史审计；若旧版权限仍被非 `platform_admin` 角色引用则 MUST 拒绝升级。

#### Scenario: 旧卷携带预发布初始数据
- **WHEN** 数据库已应用原始 `202612290002` 且主体与角色匹配可信旧快照，执行新镜像 migrate up
- **THEN** 新版迁移成功，保留原迁移记录与旧凭据、业务数据和审计，完整迁移后目录收敛为 10 个资源/28 个权限，平台与租户模板授权收敛为 17/11 项，并写入初始租户成员与 `tenant_admin` 分配

#### Scenario: 旧版权限被自定义角色使用
- **WHEN** 非 `platform_admin` 角色仍引用旧版 `platform:member` 权限，执行新镜像 migrate up
- **THEN** 迁移非零失败并整体回滚，不删除旧目录或授权
