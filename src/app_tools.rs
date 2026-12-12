// Broken entry inspection and target relocation workflows.
use super::*;

#[derive(Clone)]
pub(super) struct BrokenEntry {
    pub(super) id: i64,
    pub(super) name: String,
    pub(super) target: String,
    pub(super) reason: String,
    pub(super) relocatable: bool,
}

impl App {
    /// Arms the in-window relocate panel. Returns false when the target has no path to
    /// re-point, so callers can fall back to a plain status message.
    pub(super) fn show_relocate(
        &mut self,
        id: i64,
        message: &str,
        error_relocatable: bool,
    ) -> bool {
        let Some(entry) = self.entries.iter().find(|e| e.id == id) else {
            return false;
        };
        if !error_relocatable || !entry.target.relocatable() {
            return false;
        }
        self.relocate_pending = id;
        self.main.set_relocate_name(entry.name.clone().into());
        self.main.set_relocate_target(entry.target.value().into());
        self.main.set_relocate_message(message.into());
        self.main.set_relocate_open(true);
        true
    }

    pub(super) fn begin_relocate(&mut self) {
        if self.relocate_pending == 0 {
            return;
        }
        self.dialog(DialogKind::RelocateTarget);
    }

    pub(super) fn apply_relocate(&mut self, value: String) -> Result<()> {
        let id = self.relocate_pending;
        if self
            .editor
            .as_ref()
            .is_some_and(|session| session.original.id == id)
        {
            return Err(Error::Invalid(
                raptim::i18n::t(
                    "请先关闭此项目的编辑窗口",
                    "Close the editor for this item first",
                )
                .into(),
            ));
        }
        let Some(original) = self.entries.iter().find(|e| e.id == id).cloned() else {
            self.relocate_pending = 0;
            return Ok(());
        };
        let mut updated = original.clone();
        updated.target = original.target.with_path(&value)?;
        self.store.relocate_entry_checked(&updated, &original)?;
        self.relocate_pending = 0;
        self.main.set_relocate_open(false);
        self.broken_items.retain(|item| item.id != id);
        if self.main.get_broken_open() {
            self.sync_broken_ui();
        }
        self.report_refresh();
        self.fill_icons(vec![(id, updated.target)]);
        Ok(())
    }

    pub(super) fn begin_broken_check(&mut self) {
        if !self.finish_inline() {
            return;
        }
        self.user_summon_edge();
        self.broken_items.clear();
        self.main.set_broken_items(ModelRc::default());
        self.main.set_broken_loading(true);
        self.main.set_broken_open(true);
        let entries: Vec<(i64, String, Target)> = self
            .entries
            .iter()
            .map(|e| (e.id, e.name.clone(), e.target.clone()))
            .collect();
        let data_dir = self.data_dir.clone();
        self.broken_generation = self.broken_generation.wrapping_add(1);
        let epoch = self.broken_generation;
        let sink = self.events.clone();
        std::thread::spawn(move || {
            let needs_apps = entries
                .iter()
                .any(|(_, _, target)| matches!(target, Target::App { .. }));
            let installed: std::collections::HashSet<String> = if needs_apps {
                platform::installed_apps()
                    .into_iter()
                    .map(|(aumid, _)| aumid.to_lowercase())
                    .collect()
            } else {
                Default::default()
            };
            let mut found = Vec::new();
            for (entry_id, entry_name, entry_target) in entries {
                let resolved = raptim::paths::resolve_for_shell(&entry_target, &data_dir);
                let reason = match &resolved {
                    Target::Url { .. } => None,
                    Target::App { aumid } => {
                        if installed.contains(&aumid.to_lowercase()) {
                            None
                        } else {
                            Some(raptim::i18n::t(
                                "未找到对应的已安装应用",
                                "Installed app not found",
                            ))
                        }
                    }
                    Target::Folder { path } => {
                        let p = std::path::Path::new(path);
                        if p.is_dir() {
                            None
                        } else {
                            Some(raptim::i18n::t(
                                "目标文件夹不存在",
                                "Target folder does not exist",
                            ))
                        }
                    }
                    Target::Program { path, .. }
                    | Target::File { path }
                    | Target::Shortcut { path, .. } => {
                        let p = std::path::Path::new(path);
                        if p.is_file() {
                            None
                        } else {
                            Some(raptim::i18n::t(
                                "目标文件或快捷方式不存在",
                                "Target file or shortcut does not exist",
                            ))
                        }
                    }
                };
                if let Some(reason) = reason {
                    found.push(BrokenEntry {
                        id: entry_id,
                        name: entry_name,
                        target: entry_target.value().to_string(),
                        reason: reason.to_string(),
                        relocatable: entry_target.relocatable(),
                    });
                }
            }
            sink.send(AppEvent::BrokenCheckReady {
                epoch,
                items: found,
            });
        });
    }

    pub(super) fn sync_broken_ui(&self) {
        let items: Vec<_> = self
            .broken_items
            .iter()
            .map(|b| BrokenOption {
                id: b.id as i32,
                name: b.name.clone().into(),
                target: b.target.clone().into(),
                reason: b.reason.clone().into(),
                relocatable: b.relocatable,
            })
            .collect();
        self.main
            .set_broken_items(Rc::new(VecModel::from(items)).into());
    }

    pub(super) fn remove_broken_entry(&mut self, id: i64) {
        if self.editor.as_ref().is_some_and(|e| e.original.id == id) {
            self.status(raptim::i18n::t(
                "请先关闭此项目的编辑窗口",
                "Close the editor window for this item first",
            ));
            return;
        }
        if let Err(e) = self.store.delete_entry(id) {
            self.status(e);
            return;
        }
        self.broken_items.retain(|item| item.id != id);
        self.sync_broken_ui();
        if self.main.get_selected_id() == id as i32 {
            self.main.set_selected_id(0);
        }
        self.report_refresh();
    }
}
