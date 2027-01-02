# Design

## Context

项目由根目录下的 `iam/` 后端与 `website/` 前端组成。此前 `compose.yaml`、`Makefile` 与 `scripts/dev-env.py` 位于 `iam/`，只编排后端与 PostgreSQL，前端需要单独构建与访问。现在需要在仓库根目录统一交付：一条命令完成镜像构建、环境生成、迁移、初始化、前端构建、API 与 Nginx 启动，并提供统一的前端与 API 访问入口。

## Goals / Non-Goals

**Goals:**

- 根目录 `compose.yaml` 统一编排 `postgres`、`migrate`、`seed`、`api`、`web-build`、`nginx`。
- 所有容器与存储卷使用显式 `jade-*` 名称。
- Nginx 使用官方镜像并与前端构建产物解耦，同时提供前端访问、`/api/` 代理与 `/health/` 代理。
- 根目录 `Makefile` 提供一键构建、启动、停止；首次运行自动生成本地 `.env` 且不覆盖已有配置。
- 根目录 `README.md` 保持简洁，只包含项目功能与快速启动。

**Non-Goals:**

- 不修改后端 Rust 业务模块、DDD 分层、HTTP 契约、数据库迁移或权限模型。
- 不引入生产级 TLS、Kubernetes、外部反向代理或密钥管理平台；Compose 仍为本地/单机开发交付。
- 不自动迁移旧的 `iam-phase01` 项目卷数据。

## Decisions

### 决策 1：根目录统一 Compose 与 Makefile

将 `compose.yaml`、`Makefile`、`scripts/dev-env.py` 上移到仓库根目录，相对路径分别指向 `./iam` 与 `./website`。根目录 `Makefile` 的核心目标为 `build`、`start`、`stop`，并保留后端 `fmt`、`clippy`、`test`、`api-build`、`sqlx-check`、`openapi` 与 `check` 目标。`make start` 依赖 `env` 目标，首次自动生成 `0600` 的根目录 `.env`。

### 决策 2：前端构建与官方 Nginx 运行时解耦

`website/Dockerfile` 只负责用 Node 构建前端静态资源并输出到镜像 `/dist`；`web-build` 一次性容器将产物复制到共享卷 `jade-web-dist` 后退出。`nginx` 服务直接使用官方 `nginx:1.27-alpine` 镜像，挂载 `jade-web-dist` 到 `/usr/share/nginx/html:ro`，挂载 `website/nginx.conf` 到 `/etc/nginx/conf.d/default.conf:ro`，不再把前端构建镜像命名为 Nginx。

### 决策 3：Nginx 统一入口与动态上游解析

Nginx 的 `WEB_PORT`（默认 `8088`）映射到容器 `80`，暴露前端与 API：`/` 提供 SPA 静态文件与路由回退，`/api/` 保留原始前缀反向代理到 `api:8080`，`/health/` 代理后端健康探针，`/healthz` 作为 Nginx 自身健康检查。通过 `resolver 127.0.0.11 valid=10s ipv6=off` 配合变量 `proxy_pass`，确保 API 容器重建后 Nginx 能重新解析容器地址。API 保留 `127.0.0.1:8080` 直连用于本地调试。

### 决策 4：显式命名与共享卷

Compose 为全部服务设置 `container_name: jade-<service>`，为两个卷设置显式 `name`：`jade-postgres-data` 与 `jade-web-dist`。`web-build` 每次启动先清理再复制 `/dist/.` 到 `/target`，避免旧构建文件残留；`nginx` 以只读方式挂载前端卷。`make stop` 使用 `docker compose down --remove-orphans`，保留两个命名卷。

### 决策 5：容器内前端构建版本兼容

构建阶段固定使用可拉取的 `node:22.23.5-bookworm-slim`，并在 `pnpm install` 时允许低于 `package.json` 声明的小版本，避免因镜像源标签差异阻断构建；前端产物仍通过类型检查与 Vite 生产构建。

## Risks / Trade-offs

- **旧卷数据不自动迁移**：Compose 项目名与卷名改为显式 `jade-*` 后，旧的 `iam-phase01_postgres-data` 不会自动挂载；需要保留数据时应手动迁移。
- **完整栈未在本地执行**：当前环境通过实际 `docker compose build web-build` 与 `docker compose config` 验证构建与编排；完整 `make start` 依赖后端镜像构建与 PostgreSQL 容器启动，未在本轮执行。
- **显式容器名限制扩展**：显式 `container_name` 便于识别本地资源，但同一项目不支持横向扩容多个同服务容器；当前目标是单机开发交付。
- **Nginx 依赖 Docker DNS**：`resolver 127.0.0.11` 适用于 Compose 自定义网络；若改用 host 网络或外部 Nginx，需要调整上游解析方式。

## Migration Plan

1. 在仓库根目录新增 `compose.yaml`、`Makefile`、`README.md`、`.env.example` 与 `scripts/dev-env.py`。
2. 新增 `website/Dockerfile`、`website/nginx.conf`、`website/.dockerignore`，构建阶段产出静态资源并由官方 Nginx 容器挂载。
3. 删除 `iam/Makefile`、`iam/compose.yaml`、`iam/scripts/dev-env.py`，同步 `iam/README.md`、`iam/docs/configuration.md` 与恢复验证脚本路径。
4. 在根目录执行 `make env` 生成 `.env`，再执行 `make build`、`make start`；停止使用 `make stop`。
5. 如需回退，恢复 `iam/` 下旧部署文件并删除根目录新增文件；数据库数据保留在独立命名卷中。
