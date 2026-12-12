//! 每用户 Explorer 右键菜单：把文件或文件夹的路径加入指定分组。
use super::*;

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};

struct OwnedKey(HKEY);
impl Drop for OwnedKey {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

fn create_key(path: &str) -> Result<OwnedKey, String> {
    let name = wide(path);
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(name.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|e| e.to_string())?;
    }
    Ok(OwnedKey(key))
}

fn set_string(key: HKEY, name: Option<&str>, value: &str) -> Result<(), String> {
    let name = name.map(wide);
    let data = wide(value);
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    let name = name.map_or(PCWSTR::null(), |n| PCWSTR::from_raw(n.as_ptr()));
    unsafe {
        RegSetValueExW(key, name, Some(0), REG_SZ, Some(bytes))
            .ok()
            .map_err(|e| e.to_string())
    }
}

fn delete_tree(path: &str) {
    let name = wide(path);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR::from_raw(name.as_ptr()));
    }
}

/// 文件和文件夹各自一份根菜单；`SubCommands` 置空才会展开子菜单。
const TARGETS: [&str; 2] = [
    "Software\\Classes\\*\\shell\\Raptim",
    "Software\\Classes\\Directory\\shell\\Raptim",
];

fn escape_label(name: &str) -> String {
    name.replace('&', "&&")
}

pub fn remove_shell_menu() {
    for target in TARGETS {
        delete_tree(target);
    }
}

/// 按当前分组全量重建右键菜单；分组为空时只清理旧菜单。
pub fn sync_shell_menu(executable: &Path, groups: &[(i64, String)]) {
    remove_shell_menu();
    if groups.is_empty() {
        return;
    }
    let exe = executable.to_string_lossy();
    let label = crate::i18n::t("添加到 Raptim", "Add to Raptim");
    for target in TARGETS {
        let Ok(root) = create_key(target) else {
            continue;
        };
        let _ = set_string(root.0, Some("MUIVerb"), label);
        let _ = set_string(root.0, Some("Icon"), &exe);
        let _ = set_string(root.0, Some("SubCommands"), "");
        for (id, name) in groups {
            let group_key = format!("{target}\\shell\\g{id}");
            let Ok(group) = create_key(&group_key) else {
                continue;
            };
            let _ = set_string(group.0, None, &escape_label(name));
            let command_key = format!("{group_key}\\command");
            let Ok(command) = create_key(&command_key) else {
                continue;
            };
            let line = format!("\"{exe}\" --add-to-group {id} \"%1\"");
            let _ = set_string(command.0, None, &line);
        }
    }
}
