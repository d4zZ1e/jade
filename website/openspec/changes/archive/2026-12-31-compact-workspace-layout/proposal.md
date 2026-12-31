# Proposal

## Why

当前工作台保留了展示型大标题、宽松卡片与大控件，信息密度不适合中后台管理。按用户要求收紧全局布局，并让 Content 聚焦筛选和数据展示。

## What Changes

- 移除租户页可见标题、眉题和说明区，创建操作并入列表工具栏，筛选改为行内排列。
- 保留筛选/列表两卡与铺满 Content；卡片和内容内边距及间距缩小，分页紧跟表格，不留大段中间空白。
- 工作台正文 13px、常规控件 32px、行内操作 24px，缩小表格单元格与列宽；触屏操作保留 44px 目标。
- 默认侧栏 200px（折叠 56px）、顶栏 48px、底栏 32px，移除侧栏装饰文案，保留已保存的合法自定义尺寸。
- 统一密度 token 与 Naive UI theme；登录页保持原有 16px/44px 外观。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `application-navigation`: 工作台聚焦信息筛选和展示，紧凑框架且保留页面位置与可访问性。
- `appearance-preferences`: 工作台密度与登录场景分离，保留主题和触屏操作能力。

## Impact

涉及工作台外壳、导航、主题、默认设置、租户页/表单、设计基线与回归测试。无后端、认证、依赖或 API 契约变化。
