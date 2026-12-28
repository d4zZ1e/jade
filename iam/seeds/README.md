# Seed 边界

Phase 01 没有生产 IAM 业务初始化数据，seed 命令明确 no-op 并保持幂等，不创建测试账号或固定密码。测试租户模型只由 api/tests/fixtures 加载，不混入生产结构迁移。后续需要发号的 Seed 必须分配独立 worker 并使用同一持久化保护机制。
