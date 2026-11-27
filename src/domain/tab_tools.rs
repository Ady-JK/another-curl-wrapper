//! Pure operations on open request identities; no request payloads are copied.
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_groups_preserves_order_and_ignores_unknown_targets() {
        let tabs = [1, 2, 3, 4];
        assert_eq!(closing(&tabs, 2, CloseTabs::Others), vec![1, 3, 4]);
        assert_eq!(closing(&tabs, 2, CloseTabs::Right), vec![3, 4]);
        assert!(closing(&tabs, 99, CloseTabs::Others).is_empty());
        assert_eq!(closing(&tabs, 2, CloseTabs::All), tabs);
    }
    #[test]
    fn reordering_is_atomic_and_closed_tabs_are_bounded_and_project_local() {
        let mut tabs = vec![1, 2, 3];
        assert!(reorder(&mut tabs, 3, 1));
        assert_eq!(tabs, vec![3, 1, 2]);
        assert!(!reorder(&mut tabs, 9, 1));
        assert_eq!(tabs, vec![3, 1, 2]);
        let mut closed = Vec::new();
        for i in 0..35 {
            remember_closed(&mut closed, i);
        }
        assert_eq!(closed.len(), 20);
        remember_closed(&mut closed, 34);
        assert_eq!(closed.len(), 20);
        assert_eq!(reopen(&mut closed, &[15, 16, 20, 34]), Some(34));
        assert_eq!(reopen(&mut closed, &[15, 16, 20]), Some(20));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseTabs {
    Others,
    Right,
    All,
}
pub fn closing(tabs: &[u64], target: u64, scope: CloseTabs) -> Vec<u64> {
    let Some(index) = tabs.iter().position(|id| *id == target) else {
        return Vec::new();
    };
    match scope {
        CloseTabs::Others => tabs.iter().copied().filter(|id| *id != target).collect(),
        CloseTabs::Right => tabs[index + 1..].to_vec(),
        CloseTabs::All => tabs.to_vec(),
    }
}
pub fn reorder(tabs: &mut Vec<u64>, id: u64, before: u64) -> bool {
    if id == before || !tabs.contains(&id) || !tabs.contains(&before) {
        return false;
    }
    tabs.retain(|t| *t != id);
    let position = tabs.iter().position(|t| *t == before).unwrap();
    tabs.insert(position, id);
    true
}
pub fn remember_closed(closed: &mut Vec<u64>, id: u64) {
    closed.retain(|x| *x != id);
    closed.push(id);
    if closed.len() > 20 {
        closed.remove(0);
    }
}
pub fn reopen(closed: &mut Vec<u64>, available: &[u64]) -> Option<u64> {
    while let Some(id) = closed.pop() {
        if available.contains(&id) {
            return Some(id);
        }
    }
    None
}
