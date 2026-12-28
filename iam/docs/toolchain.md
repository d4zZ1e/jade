# 工具链与依赖

本机已验证 rustc 1.100.0、cargo 1.100.0，edition 2024、resolver 3。依赖精确解析结果见唯一根 Cargo.lock；通过 cargo build --workspace --locked 验证组合。SQLx 0.9.1 仅启用 postgres/runtime-tokio/tls-rustls-ring/chrono/migrate/macros/json/uuid，不启用 ORM 或其他数据库驱动。Tokio 运行时与 axum 0.8、tower 0.5、tower-http 0.7 配合。

请求关联 ID 使用 `uuid` 1.x 的 UUIDv7（启用 `v7` feature），不在项目内自行实现位布局或随机源；SQLx 额外启用 `uuid` feature 以绑定 `audit_events.request_id UUID` 列。实体主键仍由 flakemint Snowflake 生成。

TLS features 参考 https://docs.rs/sqlx/0.9.1/sqlx/ ，生产连接还必须强制 verify-full，不以启用 TLS feature 代替证书和主机名验证。

Snowflake 使用 [flakemint 0.1.0](https://docs.rs/flakemint/0.1.0/flakemint/)，仅启用 std；不启用 IP 推导、metrics、tracing 或库内 serde。统一配置 2026-01-01 UTC epoch、41/10/12 位及回拨立即失败策略，调用 try_next_id，库负责并发与序列算法。项目只保留正数 i64/十进制字符串适配和显式 worker 配置校验，不包含本地 Snowflake 算法。

当前构建验证仅证明已落地部分可编译；完整 P0 验收、数据库权限、离线元数据与 Docker 结果仍按任务分别记录。

OpenAPI 规范校验使用开发工具 openapi-spec-validator 0.9.0（requirements-dev.txt），在独立 Python 虚拟环境安装；该工具不进入 Rust runtime 镜像。完整 make check 要求已激活该环境、与锁定 SQLx 一致的 sqlx-cli 和专用测试 DATABASE_URL。
