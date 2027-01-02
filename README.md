# Jade IAM

Jade IAM 是一个前后端一体的多租户身份与访问管理平台。

## 项目功能

- **统一认证**：账号密码登录、JWT Access/Refresh Token、平台/租户工作空间切换
- **用户与凭据**：全局用户管理、独立密码凭据设置与撤销
- **租户与成员**：共享 Schema 租户目录、成员生命周期与租户上下文
- **统一授权**：Casbin RBAC with Domains、资源/权限目录、角色与成员角色分配
- **审计与安全**：请求审计、限流、健康探针、统一响应与错误信封
- **管理前端**：Vue 3 + Naive UI 工作台，覆盖登录、租户、用户、角色、成员与租户总览

## 快速启动

依赖：Docker（含 Compose）、Make 与 Python 3。

```sh
# 一键构建并启动 PostgreSQL、迁移、初始化、API、前端构建与 Nginx
make start

# Nginx 统一入口：http://localhost:8088
# 前端访问：http://localhost:8088
# API 访问：http://localhost:8088/api/v1/...（经 Nginx 转发）
# 健康探针：http://localhost:8088/health/ready
# 用户名：platform.admin
# 初始密码：查看根目录 .env 中的 IAM_INITIAL_ADMIN_PASSWORD
```

首次执行 `make start` 会自动生成仅本地使用的 `.env`（权限 0600，已加入 Git 忽略），并完成数据库迁移、目录/角色同步、初始管理员凭据初始化以及前后端启动。

前端静态资源由 `web-build` 构建到共享卷，`nginx` 服务直接使用官方 `nginx` 镜像提供前端访问，并反向代理 `/api/` 与 `/health/`。

后端 API 同时保留 `http://localhost:8080` 直连端口，便于本地调试。

常用命令：

```sh
make build   # 一键构建后端镜像与前端静态资源
make start   # 一键启动（自动构建并启动全部服务）
make stop    # 一键停止（保留数据库数据卷）
make ps      # 查看服务状态
make logs    # 查看服务日志
```

更多文档见 [后端说明](iam/README.md)、[前端说明](website/README.md) 与 [API 契约](iam/api/openapi.yaml)。
