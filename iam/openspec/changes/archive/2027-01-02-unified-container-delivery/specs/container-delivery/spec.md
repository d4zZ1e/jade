# Spec Delta

## MODIFIED Requirements

### Requirement: Compose 依赖与持久化

仓库根目录 Compose MUST 统一编排 `postgres`、`migrate`、`seed`、`api`、`web-build` 与 `nginx`，数据库与前端静态产物 MUST 使用命名持久卷；`postgres` 配置健康检查，`migrate` 等待数据库健康，`seed` 等待迁移成功，`api` 等待迁移与初始化成功，`nginx` 等待 API 健康与前端静态资源构建完成。同镜像 MUST 运行迁移、初始化与 API 命令，使用独立迁移和运行账号；容器与存储卷 MUST 使用显式 `jade-*` 名称；生产数据库不得默认暴露公网端口。

#### Scenario: 从空卷启动

- **WHEN** 在仓库根目录执行 `make build` 与 `make start`（或等价的 compose build 与 up）
- **THEN** 数据库健康后完成一次性迁移与 `seed`，前端静态资源写入共享卷，API ready 后 Nginx 启动；重启不丢数据，迁移或 `seed` 失败时 API 与 Nginx 不启动

## ADDED Requirements

### Requirement: 前后端统一 Nginx 入口

Nginx MUST 直接使用官方 `nginx` 镜像作为独立容器，挂载前端构建产物与只读配置，不得将前端构建镜像改名为 Nginx 运行时。前端 MUST 由独立构建阶段产出静态资源并写入共享卷；Nginx MUST 提供静态前端与 SPA 回退、保留 `/api/` 前缀到 API 的反向代理，以及 `/health/` 健康探针代理，并通过 `WEB_PORT`（默认 `8088`，绑定本机回环）统一提供前端与 API 访问。API MUST 保留本机回环直连端口用于调试。

#### Scenario: 统一入口访问前端与 API

- **GIVEN** 数据库、迁移、初始化、API 与前端构建均已完成
- **WHEN** 访问 Nginx 入口的 `/`、`/api/v1/...` 与 `/health/ready`
- **THEN** `/` 返回前端静态应用并支持前端路由回退，`/api/` 保留原始前缀转发到 API，`/health/ready` 转发到 API 就绪探针

#### Scenario: API 重建后继续解析

- **GIVEN** API 容器已重建并可能获得新的容器地址
- **WHEN** 客户端通过 Nginx 请求 `/api/`
- **THEN** Nginx 通过 Docker 内置 DNS 动态解析并转发到当前 API 容器

### Requirement: 根目录一键构建与启停

仓库根目录 MUST 提供 `README.md`、`Makefile`、`compose.yaml`、`.env.example` 与本地环境生成脚本。`Makefile` MUST 提供 `make build`、`make start`、`make stop` 一键目标；`make start` 首次运行 MUST 自动生成权限 `0600` 的本地 `.env` 且不覆盖已有文件；`make stop` MUST 停止并移除容器但保留命名数据卷；根目录 `README.md` MUST 只包含项目功能与快速启动说明。

#### Scenario: 首次一键启动

- **GIVEN** 干净检出且不存在本地 `.env`
- **WHEN** 执行 `make start`
- **THEN** 自动生成本地 `.env`，构建前后端镜像与静态资源，启动 PostgreSQL、迁移、初始化、API 与 Nginx，并保留数据库卷供后续启动复用

#### Scenario: 一键停止保留数据

- **GIVEN** 全部服务已启动并写入数据
- **WHEN** 执行 `make stop`
- **THEN** 容器与网络被移除，`jade-postgres-data` 与 `jade-web-dist` 存储卷保留，再次执行 `make start` 可复用已有数据库数据
