# Tasks

## 1. 四层目录与模块出口

- [x] 1.1 将 `audit`、`auth`、`credential`、`health`、`member`、`overview`、`permission`、`resource`、`role`、`tenant`、`user` 迁移到按需创建的 `domain/`、`service/`、`infrastructure/`、`http/` 目录，验证：不存在空目录且各模块 `mod.rs` 仅声明子模块与必要导出
- [x] 1.2 为各模块拆分 `domain/error.rs` 与 `http/error.rs`，将 `IntoResponse` 与 HTTP 协议映射归入 `http/`，验证：`cargo check --workspace --all-targets` 通过
- [x] 1.3 更新 `api/src/lib.rs`、`api/src/state.rs` 与测试路径引用，验证：公开导出保持兼容且 `--all-targets` 编译通过

## 2. Repository trait 与基础设施实现

- [x] 2.1 在各模块 `domain/repository.rs` 定义 Repository trait，在 `infrastructure/repository.rs` 为 `PgConnection` 实现，验证：SQL Row 与 SQLx 类型不跨层导出
- [x] 2.2 保留并适配按需的 `infrastructure/tx.rs` 事务片段，改用 Repository trait 或本模块基础设施入口，验证：`tx` 不自行提交事务且无跨模块表访问
- [x] 2.3 将密码哈希、JWT 编解码、限流、Casbin 策略求值与审计存储分别归位到对应模块 `infrastructure/`，验证：`cargo check --workspace --all-targets` 通过

## 3. 移除 application 层并归位用例

- [x] 3.1 移除 `api/src/application/`，将 `AuthService`、`CredentialUseCases`、`MemberUseCases`、`RoleService` 分别归位到所属模块 `service/`，验证：搜索不存在 `crate::application` 或 `api/src/application` 引用
- [x] 3.2 保持跨模块事务、行锁顺序、成功审计与失败审计语义，验证：相关用例代码与测试目标在 `--all-targets` 下编译通过
- [x] 3.3 更新 `docs/architecture.md`、模块文档与 `README.md` 的四层布局说明，验证：文档不再描述扁平布局或共享 application 层

## 4. 静态验证

- [x] 4.1 运行 `cargo fmt --all -- --check`，验证：无格式差异
- [x] 4.2 运行 `SQLX_OFFLINE=true cargo check --workspace --all-targets`，验证：编译通过且零警告
- [x] 4.3 运行 `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`，验证：无 clippy 告警
- [x] 4.4 运行 `git diff --check`，验证：无空白错误
- [x] 4.5 检查 `find api/src -type d -empty` 与旧模块路径引用，验证：无空目录、无残留 application 引用
- [x] 4.6 当前环境无可用 Docker，未运行依赖真实 PostgreSQL 的 `cargo test`；记录该限制于 `docs/verification.md`
