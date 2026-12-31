# Tasks

## 1. 权限边界收敛

- [x] 1.1 移除 `platform:member` 资源与权限，平台目录收敛为 9 个资源/27 个权限、`platform_admin` 17 项授权。
- [x] 1.2 不注册平台跨租户成员与租户角色管理路由，平台主体访问返回 404；平台 SQL 只操作平台域资源。
- [x] 1.3 保持租户内部成员、角色与角色分配仅经可信 `TenantContext` 在 `tenant:<tenant_id>` 域访问。
- [x] 1.4 保留本地可信 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 成对 bootstrap，幂等建立首个 active 成员与 `tenant_admin` 并写 system 审计。

## 2. 可信初始数据源

- [x] 2.1 以 `migrations/initial_data.sql`（版本 `202612310001`）写入初始 `default` 租户、`platform.admin` 用户、9/27 目录、17/10 系统授权、平台角色分配、初始租户成员关系与成员角色分配。
- [x] 2.2 不写入 `user_credentials`；使用冻结 Snowflake ID/UUID v7，新库初始化生成 71 条 system 成功审计。
- [x] 2.3 更新 `seeds/initial-iam-ids.json`、文档与 OpenSpec 规范，明确初始成员关系不由平台角色推导。

## 3. 旧卷升级与迁移兼容

- [x] 3.1 `MIGRATOR` 显式编入 `202612310001`，`migrate_up` 预检与 `verify_schema` 只允许可信旧版本 `202612290002` 的原始校验和，拒绝其他未知版本。
- [x] 3.2 `initial_data.sql` 对旧卷校验可信主体后清理旧版 `platform:member` 目录与模板授权，补写 `default` 成员与 `tenant_admin` 分配，保留已有凭据、业务数据与历史审计。
- [x] 3.3 增加旧卷升级、非 `platform_admin` 引用冲突、未知版本拒绝、重复 up 与不可逆 down 回归测试。
- [x] 3.4 修复 `scripts/verify-initial-restore.py` 历史迁移加载方式并完成备份恢复演练。

## 4. 验证与交付

- [x] 4.1 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过。
- [x] 4.2 `SQLX_OFFLINE=true cargo test --workspace --locked --offline` 通过（247 项测试，0 失败）。
- [x] 4.3 `openspec validate --all --strict` 通过（20 项规范）。
- [x] 4.4 实际 `docker compose build` 与 `docker compose up -d --force-recreate` 成功：旧卷升级后迁移退出 0、API 健康，数据为 9/27 权限、17/10 授权、1 条初始成员关系且凭据保留。
