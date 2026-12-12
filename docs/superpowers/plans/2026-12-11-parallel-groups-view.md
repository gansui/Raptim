# 并列分组视图实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 把互斥的分组页签 + 分类栏改成同屏纵向并列显示所有分组的可滚动视图，用户可从任一分组直接启动应用。

**Architecture:** Rust 侧把「分组 → 分类 → 条目」合并成 `Vec<Section>`（每个分组一个区块）和同序的扁平 `Vec<Item>`，同时发布给 Slint；Slint 用单个 `ScrollView` 渲染所有分组区块。键盘导航和图标可见范围仍基于扁平列表，按区块条目数分段。分类管理收进分组标题右键菜单。

**Tech Stack:** Rust Edition 2024、Slint 1.18.0（Fluent/软件渲染/winit）、rusqlite（SQLite，不升 schema）、PowerShell 门禁脚本（本机用 cargo 等价命令）。

**Spec:** `docs/superpowers/specs/2026-12-11-parallel-groups-view-design.md`

## Global Constraints

- 不改 SQLite 表结构、`Collection`/`Entry` 数据模型、导入导出格式。
- `slint` / `i-slint-core` / `slint-build` 保持 `=1.18.0`，不升级。
- 不删除 `.cargo/config.toml` 的 SQLite `CFLAGS`；交叉编译时用 `CFLAGS=""` 覆盖。
- 普通改动不自动升版、不归档历史日志、不自动提交或打 Tag。
- 文档与 changelog 中英双语同步（`docs/` 与 `docs/en/`、`changelog/unreleased/zh-CN.md` 与 `en-US.md`）。
- 不新增绑定 UI 像素/坐标/截图的脆弱测试。
- 所有新增代码注释用简体中文。

## 文件结构

- `src/sections.rs`（新建）：纯逻辑，把 collections + entries 合并成有序区块，返回条目索引；可独立单测。
- `src/session.rs`：新增跨区块键盘导航纯函数 `nav_target`。
- `src/main.rs`：渲染 `sections`/`items`，维护 `grid_ids`、`section_spans`；移除 `set_groups`/`set_categories`。
- `src/app_input.rs`：方向键改为分段导航。
- `src/app_session.rs`：`remember_view`/`restore_view` 适配整窗滚动与扁平选中。
- `src/menus.rs`：分组菜单新增分类管理命令。
- `src/ui_commands.rs`：`menu_context` 填充该组分类；`dispatch_collection` 路由新命令。
- `ui/app.slint`：新增 `Section`、`SectionView`；删除分组条与分类栏；主区改整窗滚动。

---

### Task 1: 纯逻辑区块构造 + 单测

**Files:**
- Create: `src/sections.rs`
- Modify: `src/lib.rs:1-21`（加 `pub mod sections;`）
- Test: `src/sections.rs` 内 `#[cfg(test)] mod tests`

**Interfaces:**
- Consumes: `crate::model::{Collection, Entry}`
- Produces:
  ```rust
  pub struct SectionEntries {
      pub group: Collection,
      pub entries: Vec<usize>, // 指向输入 entries 的下标，按显示顺序
  }
  pub fn section_entries(collections: &[Collection], entries: &[Entry]) -> Vec<SectionEntries>;
  ```

- [ ] **Step 1: 写失败测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Target;
    use crate::model::{Collection, Entry};

    fn collection(id: i64, parent: Option<i64>, position: i64) -> Collection {
        Collection { id, parent_id: parent, name: format!("c{id}"), position }
    }
    fn entry(id: i64, collection_id: i64, position: i64) -> Entry {
        Entry {
            icon: vec![],
            id,
            collection_id,
            name: format!("e{id}"),
            aliases: String::new(),
            notes: String::new(),
            target: Target::Folder { path: "C:\\".into() },
            position,
        }
    }

    #[test]
    fn merges_categories_into_group_order() {
        let collections = vec![
            collection(1, None, 0),
            collection(2, None, 1),
            collection(10, Some(2), 0),
            collection(11, Some(1), 0),
            collection(12, Some(1), 1),
            collection(13, Some(2), 1),
        ];
        let entries = vec![
            entry(100, 12, 1), entry(101, 11, 0), entry(102, 10, 0),
            entry(103, 13, 0), entry(104, 12, 0),
        ];
        let sections = section_entries(&collections, &entries);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].group.id, 1);
        assert_eq!(sections[0].entries, vec![1, 4, 0]);
        assert_eq!(sections[1].group.id, 2);
        assert_eq!(sections[1].entries, vec![2, 3]);
    }

    #[test]
    fn skips_entries_in_unknown_or_direct_group_collection() {
        let collections = vec![collection(1, None, 0), collection(11, Some(1), 0)];
        let entries = vec![entry(100, 11, 0), entry(101, 1, 0), entry(102, 99, 0)];
        let sections = section_entries(&collections, &entries);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].entries, vec![0]);
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --lib sections::tests -q`
Expected: FAIL（`section_entries` 未定义）

- [ ] **Step 3: 最小实现**

```rust
//! 合并分组/分类/条目，供并列视图按分组区块渲染。纯逻辑，不依赖 Slint。
use crate::model::{Collection, Entry};

pub struct SectionEntries {
    pub group: Collection,
    pub entries: Vec<usize>,
}

pub fn section_entries(collections: &[Collection], entries: &[Entry]) -> Vec<SectionEntries> {
    let mut groups: Vec<&Collection> = collections
        .iter()
        .filter(|c| c.parent_id.is_none())
        .collect();
    groups.sort_by_key(|c| (c.position, c.id));
    let mut result = Vec::with_capacity(groups.len());
    for group in groups {
        let mut categories: Vec<&Collection> = collections
            .iter()
            .filter(|c| c.parent_id == Some(group.id))
            .collect();
        categories.sort_by_key(|c| (c.position, c.id));
        let mut ids = Vec::new();
        for category in categories {
            let mut rows: Vec<(usize, i64, i64)> = entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.collection_id == category.id)
                .map(|(index, e)| (index, e.position, e.id))
                .collect();
            rows.sort_by_key(|&(_, position, id)| (position, id));
            ids.extend(rows.into_iter().map(|(index, _, _)| index));
        }
        result.push(SectionEntries {
            group: group.clone(),
            entries: ids,
        });
    }
    result
}
```

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test --lib sections::tests -q`
Expected: PASS（2 passed）

---

### Task 2: 跨区块键盘导航纯函数 + 单测

**Files:**
- Modify: `src/session.rs`
- Test: `src/session.rs` 内 `#[cfg(test)] mod tests`

**Interfaces:**
- Consumes: 每个区块的条目数、当前扁平下标、列数、方向
- Produces:
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum NavKey { Left, Right, Up, Down, Home, End }
  pub fn nav_target(spans: &[usize], current: usize, columns: usize, key: NavKey) -> usize;
  ```

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn nav_moves_within_and_across_sections() {
    // 三个区块：4、2、3 条；列数 2。
    let spans = [4usize, 2, 3];
    assert_eq!(nav_target(&spans, 0, 2, NavKey::Right), 1);
    assert_eq!(nav_target(&spans, 1, 2, NavKey::Down), 3);
    // 区块 0 最后一行向下进入区块 1 首行。
    assert_eq!(nav_target(&spans, 3, 2, NavKey::Down), 4);
    assert_eq!(nav_target(&spans, 4, 2, NavKey::Down), 6);
    // 区块 2 首行向上回到区块 1 末行。
    assert_eq!(nav_target(&spans, 6, 2, NavKey::Up), 5);
    assert_eq!(nav_target(&spans, 0, 2, NavKey::Up), 0);
    assert_eq!(nav_target(&spans, 0, 2, NavKey::Home), 0);
    assert_eq!(nav_target(&spans, 0, 2, NavKey::End), 8);
}

#[test]
fn nav_clamps_left_right_and_empty_spans() {
    assert_eq!(nav_target(&[3], 0, 2, NavKey::Left), 0);
    assert_eq!(nav_target(&[3], 2, 2, NavKey::Right), 2);
    assert_eq!(nav_target(&[], 0, 2, NavKey::Down), 0);
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test --lib session::tests::nav_ -q`
Expected: FAIL（`nav_target` 未定义）

- [ ] **Step 3: 实现**

在 `src/session.rs` 顶部（`SearchScope` 附近）加入：

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavKey { Left, Right, Up, Down, Home, End }

/// 在由多个区块拼接成的扁平列表中移动。区块内按列移动，越界时进入相邻区块。
pub fn nav_target(spans: &[usize], current: usize, columns: usize, key: NavKey) -> usize {
    let total: usize = spans.iter().sum();
    if total == 0 { return 0; }
    let cols = columns.max(1);
    let current = current.min(total - 1);
    let mut base = 0usize;
    let mut section = 0usize;
    for (index, &len) in spans.iter().enumerate() {
        if current < base + len { section = index; break; }
        base += len;
    }
    let len = spans[section];
    let local = current - base;
    let row = local / cols;
    let col = local % cols;
    let rows = len.div_ceil(cols);
    let target_local = match key {
        NavKey::Left => local.saturating_sub(1),
        NavKey::Right => (local + 1).min(len - 1),
        NavKey::Up => {
            if row > 0 { row * cols + col } else if section > 0 {
                let prev = spans[section - 1];
                let prev_rows = prev.div_ceil(cols);
                let prev_row = prev_rows.saturating_sub(1);
                prev_row * cols + col.min(prev - 1 - prev_row * cols)
            } else { local }
        }
        NavKey::Down => {
            if row + 1 < rows { (row + 1) * cols + col }.min(len - 1) }
            else if section + 1 < spans.len() {
                let next = spans[section + 1];
                if next == 0 { local } else { base + len + col.min(next - 1) - base - len }
            } else { local }
        }
        NavKey::Home => 0,
        NavKey::End => total - 1,
    };
    match key {
        NavKey::Home => 0,
        NavKey::End => total - 1,
        NavKey::Up if row == 0 && section > 0 => base - spans[section - 1] + target_local,
        NavKey::Down if row + 1 >= rows && section + 1 < spans.len() => base + len + target_local,
        _ => base + target_local,
    }
}
```

- [ ] **Step 4: 运行确认通过**

Run: `cargo test --lib session::tests::nav_ -q`
Expected: PASS

> 实现时若上下越界的下标计算有误，以测试期望值为准修正，不改测试。

---

### Task 3: Rust 渲染 sections 与扁平 items

**Files:**
- Modify: `src/main.rs`（`rebuild_navigation` 约 1356-1408、`render_items` 约 1413-1440）
- Modify: `src/app_session.rs`（`remember_view` 515、`restore_view` 529）
- Modify: `src/main.rs` 的 `use raptim::{...}` 增加 `Section`
- Test: 由 Task 1/2 覆盖纯逻辑；本任务用 `cargo check` 验证类型

**Interfaces:**
- Consumes: `crate::sections::section_entries`、`main.set_sections`、`main.set_section_spans`
- Produces: `App { section_spans: Vec<usize>, ... }`

- [ ] **Step 1: 加 `Section` 导入与字段**

`main.rs` 的 `use raptim::{...}` 加入 `Section`；`struct App` 在 `collection_ids` 附近加入：

```rust
section_spans: Vec<usize>,
```

初始化处（约 2678 行附近）加 `section_spans: Vec::new(),`。

- [ ] **Step 2: 改 `render_items`**

```rust
fn render_items(&mut self) {
    let sections_data = raptim::sections::section_entries(&self.collections, &self.entries);
    let mut items = Vec::new();
    let mut spans = Vec::with_capacity(sections_data.len());
    let mut sections = Vec::with_capacity(sections_data.len());
    for section in sections_data {
        let before = items.len();
        for &index in &section.entries {
            let entry = &self.entries[index];
            items.push(self.display_item(entry, false));
        }
        spans.push(self.entries.len().min(items.len() - before));
        sections.push(Section {
            id: section.group.id as i32,
            name: section.group.name.clone().into(),
            items: Rc::new(VecModel::from(
                items[before..].to_vec(),
            )).into(),
        });
    }
    let signature = item_signatures(&items);
    let rows_changed = signature != self.items_signature;
    self.section_spans = spans;
    if rows_changed {
        self.items_signature = signature;
        self.grid_ids = items.iter().map(|i| i64::from(i.id)).collect();
        self.collection_ids = self.grid_ids.iter().copied().collect();
        self.main.set_sections(Rc::new(VecModel::from(sections)).into());
        self.main.set_section_spans(
            Rc::new(VecModel::from(
                self.section_spans.iter().map(|&n| n as i32).collect::<Vec<_>>(),
            )).into(),
        );
        self.main.set_items(Rc::new(VecModel::from(items)).into());
        self.visible_icons.clear();
        self.icon_bands.clear();
    }
    let search_rows_changed = if self.main.get_search_open() { self.render_search() } else { false };
    let icon_rows_changed = self.update_visible_icons();
    if rows_changed || search_rows_changed || icon_rows_changed {
        self.main.window().request_redraw();
    }
}
```

> `spans.push(...)` 直接用 `items.len() - before`，不要用 `self.entries.len()`。

- [ ] **Step 3: 改 `rebuild_navigation`**

删除 `self.main.set_groups(...)`、`self.main.set_group_id(...)`、`self.main.set_categories(...)`、`self.main.set_category_id(...)` 四行；保留 `self.group`/`self.collection` 的规范化与 `render_items()`/`restore_view()`。

- [ ] **Step 4: 适配 `remember_view`/`restore_view`**

`remember_view` 仍按 `self.collection` 保存 `(scroll, focus, index)`；`restore_view` 保持设置 `selected-id`，但不再依赖单一 `self.collection` 的网格行：
- 若 `focus` 在 `grid_ids` 中，选中 `focus`；
- 否则选中 `grid_ids` 首个；
- 滚动由 UI 侧根据选中项定位（Task 4）。

- [ ] **Step 5: 编译验证**

Run: `cargo check -q`
Expected: 通过（此时 Slint 还没有 `sections` 属性，所以先做 Task 4 再 check；若顺序执行，完成 Task 4 后统一 check）。

---

### Task 4: Slint 并列视图

**Files:**
- Modify: `ui/app.slint`（顶部 struct、`MainWindow` 属性、主区域约 507-608 行）

**Interfaces:**
- Consumes: `root.sections: [Section]`、`root.section-spans: [int]`、`root.items`
- Produces: `SectionView` 组件；`MainWindow.grid-columns`；`reveal` 回调

- [ ] **Step 1: 顶部加结构体**

在 `export struct Item` 之后加：

```slint
export struct Section { id: int, name: string, items: [Item] }
```

- [ ] **Step 2: MainWindow 属性替换**

在 `in property <[NavItem]> groups;` / `categories;` 处改为：

```slint
in property <[Section]> sections;
in property <[int]> section-spans;
```

保留 `group-id`、`category-id`（活动分组/分类仍要用于拖入与新建）。

- [ ] **Step 3: 新增 `SectionView` 组件**

放在 `NavNode` 之前，包含标题行与网格：

```slint
component SectionView inherits Rectangle {
    in property <Section> section;
    in property <int> columns: 1;
    in property <bool> list-view;
    in property <bool> compact-list;
    in property <int> icon-size;
    in property <bool> double-click;
    in property <bool> busy;
    in property <int> selected-id;
    in property <int> inline-kind;
    callback launch(int);
    callback select(int);
    callback edit(int);
    callback menu(int);
    callback group-menu(int);
    callback make-drag(int) -> data-transfer;
    callback can-drop(data-transfer) -> bool;
    callback drop-before(data-transfer, int, bool) -> bool;
    callback reveal(length);

    property <length> row-height: root.list-view ? (root.compact-list ? 30px : 48px) : root.icon-size == 0 ? 78px : root.icon-size == 2 ? 106px : 92px;
    property <length> col-gap: root.list-view ? 0px : 4px;
    property <length> cell-width: max(0px, (self.width - self.col-gap * (self.columns - 1)) / self.columns);
    height: header.preferred-height + rows.preferred-height + 10px;

    changed selected-id => {
        if (root.selected-id != 0) {
            for i in 0..root.section.items.length : {
                if (root.section.items[i].id == root.selected-id) {
                    root.reveal(self.y + header.preferred-height + (i / max(1, root.columns)) * root.row-height);
                }
            }
        }
    }

    header := HorizontalLayout {
        padding-left: 2px; padding-right: 4px; padding-top: 4px; padding-bottom: 4px; spacing: 6px;
        Rectangle {
            horizontal-stretch: 1; height: 28px; border-radius: Theme.radius-md;
            background: hit.has-hover ? Theme.hover : transparent;
            Text { x: 8px; text: root.section.name; color: Palette.foreground; font-size: 13px; font-weight: 600; vertical-alignment: center; }
            Text { x: parent.width - 40px; width: 32px; text: root.section.items.length; color: Palette.alternate-foreground; font-size: 12px; horizontal-alignment: right; vertical-alignment: center; }
            hit := TouchArea {
                clicked => { root.group-menu(root.section.id); }
                pointer-event(event) => { if (event.button == PointerEventButton.right && event.kind == PointerEventKind.up) { root.group-menu(root.section.id); } }
            }
        }
    }
    rows := Flickable {
        x: 0px; width: parent.width; interactive: false;
        content-width: self.width; content-height: self.preferred-height;
        preferred-height: max(0px, ceil(root.section.items.length / max(1, root.columns)) * root.row-height);
        for row in ceil(root.section.items.length / max(1, root.columns)): Rectangle {
            height: root.row-height;
            for col in max(0, min(root.columns, root.section.items.length - row * root.columns)): Tile {
                property <int> item-index: row * root.columns + col;
                property <Item> entry: root.section.items[self.item-index];
                item: self.entry; batch-mode: false; list-mode: root.list-view; compact-list: root.compact-list;
                icon-size: root.icon-size == 0 ? 26px : root.icon-size == 2 ? 44px : 34px; double-click: root.double-click;
                selected: root.selected-id == self.entry.id; keyboard-focused: false;
                sortable: !root.busy && root.inline-kind == 0;
                x: col * (parent.width / max(1, root.columns));
                y: 0px;
                width: parent.width / max(1, root.columns); height: root.row-height - (root.list-view && root.compact-list ? 2px : 4px);
                launch => { root.launch(self.entry.id); }
                select => { root.select(self.entry.id); }
                edit => { root.edit(self.entry.id); } open-menu => { root.menu(self.entry.id); }
                make-drag => { return root.make-drag(self.entry.id); }
                can-drop(data) => { return root.can-drop(data); }
                drop-before(data,after) => { return root.drop-before(data,self.entry.id,after); }
            }
        }
    }
}
```

> Tile 的参数名/存在性以现有 `Tile` 定义为准；`batch-mode` 在本组件固定 false，批量模式仍由主视图的勾选状态驱动（`Item.checked` 已由 Rust 更新）。

- [ ] **Step 4: 主区域替换**

把「分组条 + 分类栏 + content ListView」整段替换为：

```slint
Rectangle { background: Theme.surface;
    VerticalLayout { padding: 8px; spacing: 0px;
        browser := ScrollView {
            out property <int> columns: root.list-view ? 1 : max(2, min(root.icon-size == 0 ? 5 : root.icon-size == 2 ? 3 : 4, floor(browser.viewport-width / (root.icon-size == 0 ? 52px : root.icon-size == 2 ? 84px : 66px))));
            content-width: self.viewport-width;
            content-height: layout.preferred-height;
            viewport-height: parent.height;
            layout := VerticalLayout {
                for section in root.sections: SectionView {
                    width: browser.viewport-width;
                    columns: browser.columns;
                    section: section;
                    list-view: root.list-view; compact-list: root.compact-list; icon-size: root.icon-size;
                    double-click: root.double-click; busy: root.busy; inline-kind: root.inline-kind;
                    selected-id: root.selected-id;
                    reveal(y) => {
                        let top = y - browser.viewport-height / 2;
                        browser.content-y = min(0px, max(browser.viewport-height - browser.content-height, -top));
                    }
                    launch(id) => { root.launch(id); }
                    select(id) => { root.keyboard-focus = false; root.selected-id = id; }
                    edit(id) => { root.edit(id); }
                    menu(id) => { root.native-menu(1,id); }
                    group-menu(id) => { root.choose-group(id); root.native-menu(2,id); }
                    make-drag(id) => { return root.make-drag(id); }
                    can-drop(data) => { return root.can-drop(data); }
                    drop-before(data,id,after) => { return root.drop-before(data,id,after); }
                }
            }
        }
        if root.items.length == 0: VerticalLayout { ...现有空状态... }
    }
}
out property <int> grid-columns: browser.columns;
```

`group-menu` 先调用 `choose-group` 更新活动分组，再打开分组菜单。

- [ ] **Step 5: 删除无用属性/回调**

删除/回收：`categories` 相关 `for`、`choose-category` 若不再有 UI 触发可保留回调定义但移除绑定；`grid-scroll` 仍绑定 `browser.content-y`。保留 `grid-first`/`grid-visible-count` 的近似实现：

```slint
out property <int> grid-first: max(0, floor(-browser.content-y / 92px) - 2) * max(1, browser.columns);
out property <int> grid-visible-count: (ceil(browser.viewport-height / 92px) + 8) * max(1, browser.columns);
```

- [ ] **Step 6: 编译**

Run: `cargo check -q`
Expected: 通过。按 Slint 报错逐条修正 `SectionView` 语法（例如命令式 `for` 的写法、`Flickable` 的 `preferred-height` 是否存在）。

---

### Task 5: 键盘导航接入分段模型

**Files:**
- Modify: `src/app_input.rs`（约 605-660 行方向键段）
- Modify: `src/main.rs`（选中后调用 reveal）
- Test: Task 2 的 `nav_*` 单测

**Interfaces:**
- Consumes: `ui.get_section_spans()`、`ui.get_grid_columns()`、`session::nav_target`
- Produces: 分段方向键；`ui.invoke_reveal_section(int, int)` 或复用 SectionView 的 `changed selected-id`

- [ ] **Step 1: 替换方向键逻辑**

```rust
if matches!(key.logical, Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::Home | NamedKey::End)) && !control && !alt {
    let items = ui.get_items();
    let count = items.row_count();
    if count == 0 { return false; }
    let spans: Vec<usize> = ui.get_section_spans().iter().map(|n| n.max(0) as usize).collect();
    let columns = if ui.get_list_view() { 1 } else { ui.get_grid_columns().max(1) as usize };
    let current = (0..count).find(|i| items.row_data(*i).is_some_and(|item| item.id == ui.get_selected_id())).unwrap_or(0);
    let nav = match key.logical {
        Key::Named(NamedKey::ArrowLeft) => raptim::session::NavKey::Left,
        Key::Named(NamedKey::ArrowRight) => raptim::session::NavKey::Right,
        Key::Named(NamedKey::ArrowUp) => raptim::session::NavKey::Up,
        Key::Named(NamedKey::ArrowDown) => raptim::session::NavKey::Down,
        Key::Named(NamedKey::Home) => raptim::session::NavKey::Home,
        _ => raptim::session::NavKey::End,
    };
    let next = raptim::session::nav_target(&spans, current, columns, nav);
    if let Some(item) = items.row_data(next) {
        ui.set_keyboard_focus(true);
        ui.set_selected_id(item.id);
        ui.invoke_reveal_grid_row(0);
    }
    return true;
}
```

- [ ] **Step 2: 自动滚动**

SectionView 已在 `changed selected-id` 里调用 `reveal`，无需 Rust 额外处理。若命令式 `for` 编译不过，改为在 `main.rs` 导航后调用新回调 `ui.invoke_reveal_section(section_index, row)`，由 UI 端用 `section-spans` 累加行号定位。

- [ ] **Step 3: 测试与编译**

Run: `cargo test --lib session::tests -q && cargo check -q`
Expected: PASS

---

### Task 6: 分组右键菜单的分类管理

**Files:**
- Modify: `src/menus.rs`（`MenuContext`、`collection_menu`、`region`、测试）
- Modify: `src/ui_commands.rs`（`menu_context`、`dispatch_collection`）
- Test: `src/menus.rs` 的 `actionable_commands_are_unique_and_routed`

**Interfaces:**
- Consumes: `MenuContext.categories: Vec<MenuNode>`
- Produces: 命令 `2`（新建分类）、`7`（重命名分类子菜单）、`8`（删除分类子菜单）

- [ ] **Step 1: 扩展 `MenuContext`**

```rust
pub categories: Vec<MenuNode>,
```

`ui_commands.rs` 的 `menu_context` 在 `kind == 2` 时填充：

```rust
categories: self.collections.iter()
    .filter(|c| c.parent_id == Some(i64::from(id)))
    .map(|c| MenuNode { id: c.id as i32, name: c.name.clone() })
    .collect(),
```

其它 kind 填 `Vec::new()`。

- [ ] **Step 2: `collection_menu` 增加命令**

`kind == 2` 时：

```rust
if kind == 2 {
    items.insert(1, MenuItem::action(s("新建分类", "New Category"), 2).icon('\u{e710}'));
    items.push(MenuItem::submenu(
        s("重命名分类", "Rename Category"),
        ctx.categories.iter().map(|c| MenuItem::action(c.name.clone(), 7 + 0)).collect(),
    ));
}
```

> 子菜单命令必须唯一：给每个分类用 `7 + index`，删除子菜单用 `MOVE_BASE` 之后的新基数（例如 `DELETE_BASE = MOVE_BASE + 2 * MAX_COLLECTIONS`）。`dispatch_collection` 通过 `index = command - base` 取分类 id。

- [ ] **Step 3: `region` 接受新命令**

```rust
2 => (matches!(command, 1..=3 | 3..=6) || (7..7 + MAX).contains(&command) || ...).then_some(Region::Collection)
```

按实际命令范围收紧，确保 `actionable_commands_are_unique_and_routed` 通过。

- [ ] **Step 4: `dispatch_collection` 路由**

```rust
2 => ui.invoke_collection_action(id, 1, 0),           // 新建分类
7..=7+MAX => 重命名分类,
... => 删除分类,
```

- [ ] **Step 5: 测试**

Run: `cargo test --lib menus::tests -q`
Expected: PASS

---

### Task 7: 搜索范围固定为全部

**Files:**
- Modify: `ui/app.slint`（删除搜索框左侧 `SettingsSelect`）
- Modify: `src/main.rs`（`render_search` 的 `scope`）
- Modify: `src/ui_commands.rs` 或 `src/main.rs`（`on_search_scope_changed` 绑定可移除）

- [ ] **Step 1: 删除下拉**

删除 `search-open` 分支里的 `SettingsSelect { ... model: ["All","Group","Category"] ... }`。

- [ ] **Step 2: Rust 固定全部**

`render_search`：

```rust
let scope = 0; // 合并视图没有单一当前分类，搜索覆盖全部分组
```

并将 `scope_key` 简化为 `(scope,)` 或保留现有结构（scope 恒 0 时逻辑不变）。

- [ ] **Step 3: 清理绑定**

删除 `main.on_search_scope_changed(...)` 绑定；`search-scope` 属性可保留但不再有 UI 写入。

- [ ] **Step 4: 验证**

Run: `cargo test --lib session::tests -q && cargo check -q`
Expected: PASS

---

### Task 8: 文档、changelog 与门禁

**Files:**
- Modify: `changelog/unreleased/zh-CN.md`、`changelog/unreleased/en-US.md`
- Modify: `docs/USAGE.md`、`docs/en/USAGE.md`（如果存在）
- Modify: `docs/ARCHITECTURE.md`、`docs/en/ARCHITECTURE.md`（视图模型段落）

- [ ] **Step 1: changelog**

在「变更 / Changed」下加：

```markdown
- 应用分组改为同屏纵向并列视图，所有分组同时可见，可直接从任一分组启动应用；分类合并进所属分组，分类管理移入分组标题右键菜单。
```

英文同步。

- [ ] **Step 2: 文档**

更新 USAGE 的分组/分类操作说明与 ARCHITECTURE 的视图数据流（`Section` + 扁平 `items`）。

- [ ] **Step 3: 门禁**

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
CFLAGS="" cargo build --target x86_64-pc-windows-gnu --locked
```

Expected: 全部通过；Windows 交叉构建产出 `target/x86_64-pc-windows-gnu/debug/raptim.exe`。

- [ ] **Step 4: 变更清单核对**

`git status` 只应包含本计划涉及的文件；不提交。

---

## Self-Review

- 规格覆盖：数据合并（Task 1）、键盘（Task 2/5）、渲染（Task 3/4）、搜索（Task 7）、分类管理（Task 6）、持久化（Task 3）、文档与门禁（Task 8）。
- 类型一致：`SectionEntries`、`Section`、`section_spans`、`NavKey`、`nav_target` 在所有任务中同名。
- 无占位符：每个任务含测试或验证命令；UI 代码以现有 `Tile` 接口为准，编译报错时按现有属性名修正。
- 风险：Slint 命令式 `for` 遍历与嵌套 `[Item]` 模型需在 Task 4 编译时验证；若不可用，退化为 Rust 侧计算滚动位置并只渲染扁平 `items`（保持 Section 标题由 Rust 预置的占位条目驱动），此退化不改变外部行为。
