# Spec Delta

## ADDED Requirements

### Requirement: Compact information workspace

工作台 Content SHALL 聚焦筛选和信息展示，不显示独立大标题、眉题或介绍区。筛选与列表 MUST 保持两个独立卡片并铺满可用宽度；创建和刷新置于列表工具栏，分页紧邻数据。框架 SHALL 使用紧凑默认尺寸，保留既有自定义设置和必要的页面位置语义。

#### Scenario: Open tenant management

- **WHEN** 用户进入租户管理
- **THEN** 内容从行内筛选开始，下面显示列表和操作，无独立可见页头；页面名称仍可由面包屑和辅助技术识别

#### Scenario: Dense result display

- **WHEN** 用户查看少量或较多租户记录
- **THEN** 分页紧跟表格，长表自然滚动，窄屏仅在具名表格区域内横向滚动
