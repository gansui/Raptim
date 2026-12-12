# 并列分组视图设计

- 日期：2026-12-11
- 状态：已确认设计，待实现
- 影响范围：`ui/app.slint`、`src/main.rs`、`src/app_input.rs`、`src/app_session.rs`、`src/ui_commands.rs`、`src/menus.rs`、`src/session.rs`

## 目标

把当前「顶部互斥分组页签 + 左侧分类栏 + 单分类列表」的互斥浏览方式，改成「同屏纵向并列显示所有分组」的浏览方式：

- 窗口呼出时，所有分组及其应用同时出现在同一个可滚动视图里。
- 用户可以直接从任一分组点选或键盘选中应用并启动。
- 「分类」不再作为独立切换层，而是合并进所属分组的条目列表。

## 非目标

- 不改变 SQLite 表结构、`Collection`/`Entry` 数据模型和导入导出格式。
- 不改变应用启动、图标、保护策略、贴边、热键、设置页等与本视图无关的行为。
- 不新增分组折叠、固定列数、横向分栏等未要求的功能。
- 不重做搜索结果、批量模式、编辑器和删除确认的交互。

## 术语

- **分组（Group）**：`Collection.parent_id == None` 的顶层集合。
- **分类（Category）**：`Collection.parent_id == Some(group_id)` 的二级集合。
- **条目（Entry）**：`Entry.collection_id` 指向某个分类的应用记录。
- **区块（Section）**：UI 中一个分组对应的「标题 + 合并条目网格」。
- **活动分类**：最近一次点击分组标题或条目所在的分类，仅用于拖入文件、新建分类等操作的默认目标，不再决定主视图显示内容。

## 数据与模型

Slint 新增结构体：

```slint
export struct Section {
    id: int,
    name: string,
    items: [Item],
}
```

`MainWindow` 新增：

```slint
in property <[Section]> sections;
```

保留现有 `items` 属性，含义改为「所有分组按显示顺序展开后的扁平条目列表」。`sections` 与 `items` 必须来自同一次构造，保证顺序和内容一致。

Rust 侧：

- `render_items()` 遍历所有顶层分组（按 `position`），对每个分组收集其全部分类（按 `position`）下的条目（按 `position`），构造 `Vec<Section>`。
- 同一个循环同时构造扁平 `Vec<Item>`，`grid_ids` 与 `collection_ids` 仍表示全部可见条目。
- 新增内部字段记录每个区块的条目数（`section_spans: Vec<usize>`），供键盘跨组导航使用。
- `rebuild_navigation()` 不再向 UI 发布 `groups` / `categories` 模型，但仍维护 `self.group`、`self.collection` 作为活动分组/分类；选择规则：
  - 活动分组不存在时取第一个分组。
  - 活动分类不存在或不属于活动分组时取该分组第一个分类。
  - 没有任何分组/分类时保持现有空状态处理。
- `category_for()` 保留：用于把点击到的分组 id 映射到该组第一个分类。

## UI 布局

`MainWindow` 移除：

- 顶部 34px 的 `group-tabs` 分组条。
- 左侧 76px 的 `category-scroll` 分类栏。

主区域改为：

```text
ScrollView（整窗纵向滚动）
└─ VerticalLayout
   └─ for section in root.sections
      └─ SectionView
         ├─ 标题行：分组名、条目数、右键菜单热区
         ├─ 条目网格：该区块所有条目，列数/行高沿用现有规则
         └─ 空区块提示：该分组没有条目时显示「暂无项目」
```

- 现有 `content` 的列数、`col-gap`、`cell-width`、`row-height` 计算下沉到 `SectionView`，保持网格/列表视图、图标尺寸、紧凑模式的行为。
- 区块之间用 `Theme.hairline` 分隔。
- 整个窗口只有一个滚动条；`grid-scroll` 绑定外层 `ScrollView.content-y`。
- 分组标题默认全部展开，不提供折叠。
- 标题右侧显示条目数（例如「12」），不新增额外按钮；右键菜单通过标题热区触发。

## 交互

### 选择与启动

- `selected-id` 仍是全局唯一的条目 id。
- 点击条目：设置 `selected-id`，同时更新活动分组/分类为该条目所属分类。
- 双击或按 Enter：调用现有 `launch(id)`，不依赖活动分类。
- 点击分组标题：仅更新活动分组/分类并聚焦网格，不改变可见内容。

### 键盘

方向键、Home/End 继续由 `app_input.rs` 处理，改为按区块分段导航：

- 左右：在当前区块内前后移动；到达区块两端时停在边界。
- 上下：在当前区块内按列移动；越过区块首行/末行时跳到相邻区块的对应行（相邻区块行数更少时取末行）。
- Home/End：整个扁平列表的首/末。
- 选中项变化后自动滚动到可见区域。
- Enter、F2、Delete、Shift+Enter、Alt+Enter、批量空格等现有语义保持不变。

自动滚动实现：`SectionView` 监听全局 `selected-id`，若选中项属于自身，则用自身 `y` 与行号计算目标位置，通过回调让外层 `ScrollView` 调整 `content-y`。

### 搜索

- 搜索覆盖所有分组，不再区分「当前分组 / 当前分类」。
- 移除搜索框左侧的「全部 / 当前分组 / 当前分类」下拉。
- `results`、`selected-id`、Enter 启动、F2 编辑、批量选择的现有行为保持不变。
- 搜索范围在 Rust 侧固定为 `SearchScope::All`；`SearchScope` 枚举和旧测试可保留，避免无意义删除。

### 分类管理

移除分类栏后，分类的增删改入口收进分组标题右键菜单：

- 新建分类：在该分组下创建。
- 重命名分类：子菜单列出该分组全部分类，选择后进入内联重命名。
- 删除分类：子菜单列出该分组全部分类，选择后进入现有删除确认流程。
- 分组自身的新建、重命名、排序、删除沿用现有菜单命令。

实现上复用 `collection_action(id, action, target)`：

- 新建分类：`action = 1`，`id = 分组 id`。
- 重命名：`action = 2`，`id = 分类 id`。
- 删除：`action = 3`，`id = 分类 id`。

`menus.rs` 的 `region(2, command)` 需要接受新增的分类子菜单命令编号；命令编号不得与现有编号冲突。

### 拖放

- 同分类内条目拖动排序保持现有行为。
- 跨分组/跨分类移动继续通过条目右键「移动到分类」完成。
- 外部文件拖入时归入当前活动分类；若没有活动分类则归入第一个分组的第一个分类。
- 不再依赖分类栏的 `external-category` 悬停定位；相关 UI 参数随分类栏一起移除，Rust 侧对应逻辑收敛到活动分类。

## 持久化

- `WindowState.group` / `WindowState.category` 继续保存活动分组/分类，用于恢复拖入目标和右键默认目标。
- 每个分类的滚动位置缓存（`Browsing.views`）保留，但主视图改为整窗滚动后，恢复时以扁平列表中选中条目为准进行定位。
- 不新增数据库字段。

## 错误处理

- 分组或分类在操作过程中被删除时，沿用现有 `Error::Invalid` 提示，并回退到第一个可用分组/分类。
- 没有任何分组或分类时，保持现有空状态与不可删除最后一个分组的约束。
- 区块构造中若条目引用了不存在的分类，按不可见处理，不 panic。

## 测试

纯逻辑单测（不绑定 UI 像素）：

- 多分组多分类条目合并后，`sections` 顺序与扁平 `items` 顺序一致。
- 每个区块的条目数与 `section_spans` 一致。
- 跨区块上下导航在边界处落到正确条目。
- 搜索在合并视图下覆盖所有分组。
- 点击分组标题映射到该组第一个分类。
- 分类子菜单命令编号唯一且被路由。

手工验收（需真机）：

- Slint 渲染、整窗滚动、键盘导航、右键菜单、外部拖放、批量模式。
- 混合 DPI、高对比度、讲述人。
- 交叉编译验证：`CFLAGS="" cargo build --target x86_64-pc-windows-gnu` 能产出 exe（GNU 版不嵌入 manifest/图标，正式发布仍走 MSVC）。

## 兼容性与风险

- 现有 `items` 消费者（键盘导航、删除名称查找、菜单名称查找、批量选择）继续工作，但必须保证 `items` 与 `sections` 同步更新。
- Slint 嵌套 `[Section]` 模型的性能取决于分组和条目规模；沿用现有可见图标缓存与按需渲染策略。
- 自动滚动依赖区块在布局中的 `y`，需要真机确认滚动边界与 Fluent 样式下的实际高度。
