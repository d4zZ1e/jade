SHELL := /bin/sh
COMPOSE ?= docker compose

.PHONY: help env build start stop up down restart ps logs config seed
.PHONY: fmt fmt-check clippy api-build unit-test test sqlx-check openapi check

.DEFAULT_GOAL := help

help: ## 显示可用命令
	@awk 'BEGIN {FS = ":.*## ";} /^[a-zA-Z0-9_-]+:.*## / {printf "  %-14s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

env: ## 生成本地 .env（已存在则保留）
	@test -f .env || python3 scripts/dev-env.py

build: env ## 一键构建后端镜像与前端静态资源
	$(COMPOSE) build

start: env ## 一键启动全部服务（自动构建、迁移、初始化并启动）
	$(COMPOSE) up -d --build

stop: ## 一键停止全部服务（保留数据库数据卷）
	$(COMPOSE) down --remove-orphans

up: start ## start 的别名

down: stop ## stop 的别名

restart: stop start ## 重启全部服务

ps: ## 查看服务状态
	$(COMPOSE) ps

logs: ## 查看服务日志
	$(COMPOSE) logs -f --tail=100

config: env ## 校验 Compose 配置
	$(COMPOSE) config >/dev/null

seed: ## 手动同步目录/角色（使用独立 seed worker）
	@worker=$$(sed -n 's/^APP_SEED_SNOWFLAKE__WORKER_ID=//p' .env | tail -n 1 | tr -d '\r'); \
	$(COMPOSE) run --rm -e APP_SNOWFLAKE__WORKER_ID=$${worker:-2} api seed

fmt: ## 格式化后端代码
	cd iam && cargo fmt --all

fmt-check: ## 检查后端代码格式
	cd iam && cargo fmt --all --check

clippy: ## 运行后端 clippy
	cd iam && cargo clippy --workspace --all-targets --all-features -- -D warnings

api-build: ## 离线构建后端二进制
	cd iam && SQLX_OFFLINE=true cargo build --workspace --locked

unit-test: ## 运行后端单元测试
	cd iam && cargo test --workspace --lib

test: ## 运行后端完整测试
	cd iam && SQLX_OFFLINE=true cargo test --workspace

sqlx-check: ## 校验 SQLx 离线查询元数据
	cd iam && cargo sqlx prepare --workspace --check

openapi: ## 校验 OpenAPI 契约
	cd iam && python3 -m openapi_spec_validator api/openapi.yaml

check: fmt-check clippy test api-build sqlx-check openapi ## 后端完整检查
