//! 把「分组 → 分类 → 条目」合并成按分组切分的区块，供并列视图渲染。
//! 纯逻辑，不依赖 Slint，便于单测。
use crate::model::{Collection, Entry};

pub struct SectionEntries {
    pub group: Collection,
    /// 指向输入 `entries` 的下标，按分类顺序、条目顺序排列。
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Collection, Entry, Target};

    fn collection(id: i64, parent: Option<i64>, position: i64) -> Collection {
        Collection {
            id,
            parent_id: parent,
            name: format!("c{id}"),
            position,
        }
    }
    fn entry(id: i64, collection_id: i64, position: i64) -> Entry {
        Entry {
            icon: vec![],
            id,
            collection_id,
            name: format!("e{id}"),
            aliases: String::new(),
            notes: String::new(),
            target: Target::Folder {
                path: "C:\\".into(),
            },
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
            entry(100, 12, 1),
            entry(101, 11, 0),
            entry(102, 10, 0),
            entry(103, 13, 0),
            entry(104, 12, 0),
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
