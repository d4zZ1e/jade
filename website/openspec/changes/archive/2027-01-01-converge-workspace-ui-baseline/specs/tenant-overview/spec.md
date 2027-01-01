# Spec Delta

## ADDED Requirements

### Requirement: Overview refresh notifications

刷新或重试租户总览成功后 MUST 通过 Naive UI Message 提示“租户总览已刷新。”，成功结果 MUST NOT 写入页面容器内联文字。首次进入页面的自动加载不产生刷新成功通知；加载骨架、空状态与失败重试仍保留在页面容器中。

#### Scenario: Manual refresh or retry succeeds

- **WHEN** 用户点击“刷新”或在失败后点击“重试”且请求成功
- **THEN** 页面更新卡片数据并通过 Naive UI Message 提示“租户总览已刷新。”

#### Scenario: Initial load and refresh failure

- **WHEN** 页面首次自动加载成功，或刷新／重试请求失败
- **THEN** 首次加载成功不显示刷新通知；失败显示 NAlert 错误与重试入口且不显示成功通知

## MODIFIED Requirements

### Requirement: Overview loading, refresh and request lifecycle

加载骨架与刷新按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，快速响应 MUST NOT 闪现骨架；刷新期间 MUST 保留已展示的旧总览直到新结果返回或请求失败，切换租户 MUST 清空旧租户总览。加载与刷新期间 MUST 禁止重复刷新；失败 MUST 显示中文错误说明、请求 ID（如有）与重试入口，不把失败伪装为空数据。切换租户或离开页面 MUST 取消未完成请求，迟到响应 MUST NOT 覆盖当前租户数据或产生副作用。刷新成功后 SHALL 以最新响应更新卡片。

#### Scenario: Failure and retry

- **WHEN** 总览请求返回 403、404、429、服务端错误、响应格式异常或网络失败
- **THEN** 显示对应中文错误说明、请求 ID（如有）与“重试”按钮，点击后重新请求并在成功后显示卡片

#### Scenario: Switch tenant cancels stale request

- **WHEN** 用户在总览请求未完成时切换租户或离开页面
- **THEN** 旧请求被取消，迟到响应不更新当前页面，新租户加载独立进行

### Requirement: Overview accessibility and responsive cards

总览 MUST 使用语义化标题与区域、具名 `main`、屏幕阅读器专用页面标题、可见焦点与可键盘操作的快捷入口；状态与分项 MUST 保留文字和数值，不仅依赖颜色。页面 MUST 通过铺满模式占满可用 Content 宽度，宽屏不受默认 `1200px` 最大宽度限制。页面 MUST 适配浅深主题、减少动态效果、触屏目标与 375 至 1440 CSS px 视口；指标卡 SHALL 在宽屏四列、中屏两列、窄屏单列，底部信息区在窄屏单列，整页 MUST NOT 横向溢出。

#### Scenario: Keyboard and assistive access

- **WHEN** 用户使用键盘浏览总览并通过屏幕阅读器查看状态与指标
- **THEN** 快捷入口可聚焦并带可读名称，状态与分项以文字和数值表达，页面主内容可被识别

#### Scenario: Responsive and theme matrix

- **WHEN** 用户在浅色／深色主题、减少动态效果及 375、768、1024、1440 CSS px 视口查看总览
- **THEN** 内容铺满可用 Content 宽度，卡片按断点重排、内容可读、操作可访问且整页无横向溢出
