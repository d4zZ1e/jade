# Proposal

## Why

前后端此前由 `iam/` 目录内的 Compose 与 Makefile 分别管理，缺少前端统一容器入口、根目录一键构建与启停命令，也缺少统一的环境变量生成与访问说明。需要将 PostgreSQL、迁移、初始化、API、前端静态资源构建与 Nginx 网关纳入仓库根目录统一部署，使开发者可以通过 `make build`、`make start`、`make stop` 完成全栈生命周期管理。

## What Changes

- 将 `compose.yaml`、`Makefile`、`scripts/dev-env.py` 移至仓库根目录并删除 `iam/` 下旧文件，新增根目录 `README.md` 与 `.env.example`。
- 根目录 Compose 编排 `postgres`、`migrate`、`seed`、`api`、`web-build` 与 `nginx`，统一使用 `jade-*` 容器名与存储卷名。
- 前端构建阶段仅产出静态资源到共享卷 `jade-web-dist`；`nginx` 服务直接使用官方 `nginx:1.27-alpine` 镜像挂载产物与只读配置。
- Nginx 统一提供前端静态资源、SPA 路由回退、`/api/` 保留前缀反向代理与 `/health/` 探针代理，并通过 Docker 内置 DNS 动态解析 API 容器。
- `Makefile` 提供 `make build`、`make start`、`make stop` 等一键目标；首次启动自动生成权限 `0600` 的本地 `.env`，不覆盖已有文件；`make stop` 保留命名数据卷。
- 保留 API 本机回环直连端口 `8080` 用于调试，Nginx 默认通过 `WEB_PORT`（默认 `8088`）绑定本机回环。

## Capabilities

### New Capabilities

### Modified Capabilities

- `container-delivery`: 将 Compose 编排、容器与存储卷命名、前端构建与官方 Nginx 统一入口、根目录一键命令和环境生成纳入容器交付要求。

## Impact

- 部署：新增根目录 `compose.yaml`、`Makefile`、`.env.example`、`scripts/dev-env.py`，移除 `iam/` 下对应旧文件。
- 前端：新增 `website/Dockerfile`、`website/nginx.conf`、`website/.dockerignore`，前端构建产物通过共享卷交由官方 Nginx 镜像托管。
- 文档：新增根目录 `README.md`，同步 `iam/README.md`、`iam/docs/configuration.md`，并将 `scripts/verify-restore.sh` 适配到根目录 Compose。
- 运行时：不修改后端 Rust 业务代码、HTTP 契约、数据库迁移或认证授权行为。
