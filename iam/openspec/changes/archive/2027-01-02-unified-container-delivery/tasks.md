# Tasks

## 1. 根目录统一部署与命令入口

- [x] 1.1 在仓库根目录新增 `README.md`，仅描述项目功能与快速启动，验证：内容不包含冗长实现细节
- [x] 1.2 将 `Makefile` 移至仓库根目录，提供 `build`、`start`、`stop` 一键目标并保留后端检查目标，验证：`make help` 与 `make -n build start stop seed` 通过
- [x] 1.3 将 `compose.yaml` 移至仓库根目录，编排 `postgres`、`migrate`、`seed`、`api`、`web-build`、`nginx`
- [x] 1.4 将 `dev-env.py` 移至根目录 `scripts/` 并新增 `.env.example`，验证：临时目录首次生成 11 行 `.env`、权限 `0600`、重复运行不覆盖
- [x] 1.5 删除 `iam/` 下旧 `Makefile`、`compose.yaml`、`scripts/dev-env.py`，同步 `iam/README.md` 与 `iam/docs/configuration.md`

## 2. 前端构建与官方 Nginx 入口

- [x] 2.1 新增 `website/Dockerfile` 仅产出前端静态资源，验证：`docker compose build web-build` 成功并产出 `jade-web-build:local`
- [x] 2.2 使用官方 `nginx:1.27-alpine` 镜像作为 `nginx` 服务，挂载 `jade-web-dist` 与只读 `website/nginx.conf`
- [x] 2.3 配置 `/api/`、`/health/` 反向代理、`/healthz`、SPA 回退与 Docker DNS 动态解析
- [x] 2.4 为全部容器与存储卷设置显式 `jade-*` 名称，验证：`docker compose config` 显示 `jade-postgres`、`jade-migrate`、`jade-seed`、`jade-api`、`jade-web-build`、`jade-nginx` 与 `jade-postgres-data`、`jade-web-dist`
- [x] 2.5 保留 API `127.0.0.1:8080` 直连端口用于本地调试

## 3. 静态与构建验证

- [x] 3.1 执行 `docker compose config --quiet`，验证：配置合法且服务列表包含 `postgres`、`migrate`、`seed`、`api`、`web-build`、`nginx`
- [x] 3.2 实际执行 `docker compose build web-build`，验证：前端类型检查与 Vite 构建通过，镜像 `jade-web-build:local` 构建成功
- [x] 3.3 执行 `sh -n iam/scripts/verify-restore.sh`，验证：脚本语法正确并指向根目录 `compose.yaml`
- [x] 3.4 执行 `git diff --check`，验证：无空白错误
