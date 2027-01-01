# Seed 边界

`api-server seed` 是可信初始化入口，不启动 HTTP，不执行迁移，也不创建租户、用户或固定密码：

- 连接 `database.url`，先确认迁移已全部应用；失败时不修改目录。
- 要求显式配置 `snowflake.worker_id`（`APP_SNOWFLAKE__WORKER_ID`，0-1023），无需 `auth.jwt_secret`。
- 同步代码声明的 Resource/Permission 目录：按稳定 code 保留已有 ID，更新说明与状态，停用代码中已移除的定义；并发 seed 使用事务 advisory lock 串行化。
- 同步系统角色模板：平台域 `platform_admin`，以及每个已存在租户的 `tenant_admin`，逐条列出明确权限码并回收模板中已移除的权限；不生成通配符权限。
- `--platform-admin-user-id <id>` 只供本地可信 bootstrap 使用：同一事务锁定并校验用户为 active 后，幂等分配 `platform_admin` 并写入 system 审计；disabled/removed 或不存在用户被拒绝。
- `--tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 必须成对提供，只供本地可信 bootstrap 使用：同一事务锁定并校验租户与用户均为 active，取得该租户 active 的 `tenant_admin` 系统角色，幂等建立 active 成员并授予该角色；已存在 active 成员时复用，disabled/removed 成员直接拒绝而不恢复，实际新增时写入 system `member.create` / `role.assign` 审计。

初始 `default` 租户由可信 SQL 数据源直接准备 active 成员与 `tenant_admin`；对 `default` 再次执行上述成对参数是幂等的，不新增成员、角色关系或成功审计。`serve` 不触发目录或系统角色同步。新建租户后需显式重跑可信 seed 才会出现 `tenant_admin`；首个 active 成员与 `tenant_admin` 只能由上述成对参数在本地初始化，平台 HTTP 接口不提供跨租户成员或角色管理，空窗期保持默认拒绝。两个并发 seed 进程必须分配不同 worker；命令可安全重跑，重复执行不产生重复目录、角色或授权关系。
## 显式初始化管理员凭据

正式数据已由 `migrations/initial_data.sql`（迁移版本 `202612310001`）与后续权限迁移 `migrations/202701010001_tenant_overview_permission.sql`（版本 `202701010001`）自动准备。已应用预发布版本 `202612290002` 的既有卷会先校验原迁移校验和与可信主体后原地升级，保留已有凭据与业务数据；新库直接应用 `202612310001` 后应用 `202701010001`。先完成 `migrate up`，然后使用独立 `APP_SNOWFLAKE__WORKER_ID` 执行：

```sh
api-server seed --initial-admin-password "${INITIAL_ADMIN_PASSWORD:?临时提供初始密码}"
```

参数与 `--platform-admin-user-id` 互斥，原始 UTF-8 长度须 12–128 字节、不 trim；不进入 AppConfig、不要求 JWT。目标固定为 SQL 创建且 active 的 `platform.admin`，不创建或启用用户。缺失凭据时使用现有随机盐 Argon2id PHC 存入 user_credentials；已有凭据返回 already-exists，不改变 ID、哈希、时间或凭据成功审计。应用输出仅含固定状态及白名单 ID，不回显密码或验证器。宿主 argv、shell 历史仍可能记录输入，不能把应用脱敏理解为宿主保密；不要把参数永久加入 Compose serve 配置。

目录同步、角色同步分别已提交；凭据阶段失败不撤销前两阶段。凭据与 credential.set system 成功审计共事务，失败回滚后独立写固定原因的失败审计。裸 seed 不恢复撤销凭据；显式带密码可重新创建缺失凭据，但不恢复平台角色分配或租户成员资格。轮换现有密码仍使用已有凭据管理流程。

SQL 的失败由迁移命令非零退出和脱敏部署日志记录；该边界不改变 seed/API 的独立失败审计规则。

## 初始化数据的冻结标识

`initial-iam-ids.json` 为 `migrations/initial_data.sql`（版本 `202612310001`）的一次性发号清单，由
`cargo run -p iam-http --example allocate_initial_iam_ids` 使用独立 worker 1023
生成。清单记录真实生成时间、epoch 和每条业务记录对应的审计 Snowflake ID、
RequestId UUID v7。不要重新生成或替换已发布数据迁移中的标识。

ordinal 对应：0 租户，1 用户，2–10 资源，11–37 权限，38–39 系统角色，
40–66 模板授权，67 平台角色分配，68 初始租户成员，69 初始租户成员角色分配。
completion 字段用于 `iam.initialize`。
兼容旧目录时，已有对象保留实际 ID；未插入对象的候选 ID 和审计 ID 不使用。

`migrations/202701010001_tenant_overview_permission.sql` 不属于 `initial-iam-ids.json` 的一次性初始数据快照；它使用独立冻结 Snowflake 批次（worker 1022）写入 `iam:overview` 资源、`iam:overview:read` 权限及目录审计，并按稳定的角色 ID 顺序为迁移时所有既有 `tenant_admin` 系统角色生成授权与审计关系。已发布数据迁移文件不可重新生成或改写。
