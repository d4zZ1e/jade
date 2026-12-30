# development-workflow Specification

## Purpose

为使用该脚手架的开发者提供可复现的本地开发和交付流程，使新项目能够按文档完成安装、启动、检查与构建，并在常见配置错误出现时获得清晰的恢复指引。

## Requirements

### Requirement: Reproducible dependency installation

项目 MUST 声明支持的 Node 版本及固定的包管理器版本，并提交单一依赖锁文件，允许开发者在受支持环境中按锁文件安装。

#### Scenario: Clean checkout installation

- **GIVEN** 开发者使用项目声明的 Node 与包管理器版本
- **WHEN** 开发者运行 `pnpm install --frozen-lockfile`
- **THEN** 安装成功且锁文件不发生变化

### Requirement: Development and preview commands

项目 MUST 提供 `pnpm dev`、`pnpm build` 和 `pnpm preview` 命令；开发模式支持源文件更新，生产构建输出可预览的静态应用。

#### Scenario: Local development

- **WHEN** 开发者运行 `pnpm dev` 并修改页面文本
- **THEN** 终端给出可访问地址，浏览器能够显示修改后的内容

#### Scenario: Production preview

- **WHEN** 开发者成功运行 `pnpm build` 后运行 `pnpm preview`
- **THEN** 开发者可通过预览地址访问应用，静态产物位于 `dist/`

### Requirement: Explicit quality checks

项目 MUST 提供 `pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit` 和 `pnpm test:e2e`；检查失败时返回非零退出码。检查命令 MUST 不自动改写源文件，修复命令单独提供。

#### Scenario: Type error blocks delivery

- **GIVEN** 应用包含可被静态类型检查识别的类型错误
- **WHEN** 开发者运行 `pnpm typecheck` 或 `pnpm build`
- **THEN** 命令失败并报告错误位置，不能以构建成功掩盖类型错误

#### Scenario: Formatting check is read only

- **GIVEN** 源文件存在格式不一致
- **WHEN** 开发者运行 `pnpm format:check`
- **THEN** 命令以非零退出码报告相关文件，且源文件保持原样

### Requirement: Documented environment configuration

项目 MUST 提供环境配置示例，并支持通过 `VITE_APP_TITLE` 设置应用标题；未设置或值为空白时使用 `Jade Scaffold`。文档 MUST 说明浏览器可见配置不能存放私密凭据。

#### Scenario: Default application title

- **WHEN** 开发者未设置 `VITE_APP_TITLE` 或将其设置为空白后启动应用
- **THEN** 页面品牌名称与默认文档标题使用 `Jade Scaffold`

#### Scenario: Custom application title

- **WHEN** 开发者设置非空 `VITE_APP_TITLE` 后重新启动或重新构建
- **THEN** 页面品牌名称使用该标题，页面文档标题包含该标题

### Requirement: Chinese onboarding documentation

项目 MUST 提供中文 README，包含运行环境、完整命令、目录职责、新增页面和共享状态的方法、环境配置、测试准备及静态部署方式。

#### Scenario: First run following the documentation

- **GIVEN** 开发者从干净检出开始
- **WHEN** 按 README 的前置条件和步骤操作
- **THEN** 能完成安装、启动、质量检查、生产预览，并找到端到端测试所需浏览器的安装说明
