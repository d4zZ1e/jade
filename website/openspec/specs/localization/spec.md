# localization Specification

## Purpose

定义前端仅面向简体中文与 English 的多语言能力，使用户能够在工作台内即时切换界面语言、保持偏好，并让全部可见文案、文档元数据、格式化结果与接口语言同步变化。

## Requirements

### Requirement: Supported locales and header switching

应用 MUST 仅支持 `zh-CN` 简体中文与 `en-US` English 两种语言，默认使用 `zh-CN`，不得提供其他语言选项。工作台顶栏语言入口 MUST 打开包含“简体中文”和“English”的菜单并显示当前语言；选择后 MUST 立即切换且不刷新页面。登录页与工作空间选择页 MUST 按已保存偏好显示，不新增工作台外壳。

#### Scenario: Default locale

- **GIVEN** 本地没有已保存的语言偏好
- **WHEN** 用户首次打开应用
- **THEN** 应用以简体中文显示，文档语言标记为 `zh-CN`

#### Scenario: Switch to English from the header

- **WHEN** 用户打开工作台顶栏语言菜单并选择 English
- **THEN** 当前页面、导航与文档元数据立即切换为英文，页面不刷新且地址保持不变

#### Scenario: Only two locale options

- **WHEN** 用户打开顶栏语言菜单
- **THEN** 菜单仅包含“简体中文”和“English”两项，并标识当前选择

#### Scenario: Authentication pages follow stored preference

- **GIVEN** 本地已保存 English 语言偏好
- **WHEN** 用户访问登录页或工作空间选择页
- **THEN** 页面以英文显示且文档语言标记为 `en-US`

### Requirement: Immediate localized interface

切换语言后，当前页面 MUST 无需刷新地更新全部静态业务与交互文案，包括导航、面包屑、页面标题、列表列与分页、筛选与状态、表单标签与帮助、弹窗、通知、空／加载状态及可访问名称；已显示的表单校验与可控冲突提示 MUST 即时重译。新打开页面及切换后新产生的通知、接口错误 MUST 使用当前语言；已产生的历史接口错误文本不追溯改写。品牌名称、设计性英文眉题与状态码装饰可保持固定原文。现有能力中要求中文文案的条款在 `en-US` 下 MUST 以等价英文呈现，在 `zh-CN` 下保持中文。

#### Scenario: Workspace navigation and table update

- **WHEN** 用户在工作台页面切换语言
- **THEN** 主导航、当前页标题、表格列、状态与操作按钮立即显示目标语言，不丢失当前页面数据与筛选条件

#### Scenario: Forms and dialogs update

- **WHEN** 用户在表单或弹窗打开期间切换语言
- **THEN** 标签、占位提示、帮助文字、确认与取消操作及可访问名称立即显示目标语言，输入值保持不变

#### Scenario: Subsequent pages use current language

- **GIVEN** 用户已切换为 English
- **WHEN** 用户进入尚未访问的页面
- **THEN** 该页面直接以英文显示，不出现中文回退或界面混用

### Requirement: Persisted locale with safe fallback

语言偏好 MUST 保存在本机并在刷新后恢复；存储值缺失、损坏或不属于两种受支持语言时 MUST 回退为 `zh-CN`，不得阻止应用启动。浏览器禁止访问本地存储时 MUST 不阻止当前会话切换语言，并允许刷新后回退默认语言。

#### Scenario: Restore saved locale

- **GIVEN** 用户已在工作台切换为 English
- **WHEN** 用户刷新页面或重新打开应用
- **THEN** 应用仍以英文显示

#### Scenario: Unsupported or corrupted preference

- **WHEN** 本地保存的语言值为空、无法解析或不是 `zh-CN` 或 `en-US`
- **THEN** 应用正常启动并使用简体中文

#### Scenario: Storage unavailable

- **GIVEN** 浏览器拒绝访问本地存储
- **WHEN** 用户在会话中切换语言
- **THEN** 当前页面立即切换，后续导航继续使用当前会话语言，应用不报错

### Requirement: Localized document metadata

应用 MUST 使文档语言标记、页面标题与页面描述跟随当前语言和当前页面；切换语言 MUST 立即同步这些元数据，页面标题 MUST 由当前语言的页面名称与应用标题组成。

#### Scenario: Switch updates metadata

- **WHEN** 用户切换语言
- **THEN** `<html lang>`、文档标题和描述立即更新为目标语言，不刷新页面

#### Scenario: Route title follows locale

- **GIVEN** 当前语言为 English
- **WHEN** 用户刷新或导航到另一页面
- **THEN** 文档标题使用该页面的英文名称并保留应用标题

### Requirement: Locale-aware formatting and component language

日期、时间与数字 MUST 按当前语言格式化，不得固定为中文格式；Naive UI 组件的内置文案、日期语言与分页、空状态及选择控件等界面语言 MUST 随当前语言和切换结果更新，同时保留既有主题、配色、圆角、密度与响应式规则。

#### Scenario: Locale-aware formatting

- **GIVEN** 当前语言为 English
- **WHEN** 页面显示日期、时间或数字
- **THEN** 内容按 `en-US` 格式呈现；切换回简体中文后按 `zh-CN` 格式呈现

#### Scenario: Component language updates

- **WHEN** 用户切换语言
- **THEN** Naive UI 组件内置文案同步显示目标语言，组件的颜色、尺寸与布局不因切换而变化

### Requirement: Localized API language negotiation

应用发送的 HTTP 请求 MUST 动态携带当前语言作为 `Accept-Language`，切换语言后后续请求 MUST 立即使用新值；客户端生成的错误与响应异常提示 MUST 按发生时的当前语言呈现。

#### Scenario: Request language follows current locale

- **WHEN** 用户在简体中文与 English 之间切换后发起接口请求
- **THEN** 请求头 `Accept-Language` 等于切换后的 `zh-CN` 或 `en-US`

#### Scenario: Client error follows current locale

- **GIVEN** 当前语言为 English
- **WHEN** 接口返回可识别的失败状态
- **THEN** 页面显示的客户端错误说明为英文；切回简体中文后的新错误为中文

### Requirement: Reactive validation and conflict feedback

表单校验与可预知冲突提示 MUST 保留可随语言切换重新翻译的语义状态，不得固化首次校验时的文字；用户切换语言后，已经显示的错误 MUST 立即更新为目标语言，输入值、焦点与恢复路径保持不变。

#### Scenario: Existing validation updates after switch

- **GIVEN** 用户提交空表单后看到简体中文校验错误
- **WHEN** 用户将语言切换为 English
- **THEN** 已显示字段错误与表单级错误提示立即变为英文，字段值不被清空

#### Scenario: Existing conflict hint updates after switch

- **GIVEN** 表单正在显示简体中文编码冲突提示
- **WHEN** 用户切换语言
- **THEN** 冲突提示立即变为英文且仍关联到原字段
