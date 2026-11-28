//! Bounded, memory-only storage for native font preview images.
use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PreviewKey {
    pub font: String,
    pub scale_64: u16,
    pub rgba: u32,
}
impl PreviewKey {
    pub fn new(font: &str, scale: f32, rgba: u32) -> Option<Self> {
        if !scale.is_finite() || !(1. ..=4.).contains(&scale) || !super::valid_font_name(font) {
            return None;
        }
        Some(Self {
            font: font.to_owned(),
            scale_64: (scale * 64.).round() as u16,
            rgba,
        })
    }
    pub fn scale(&self) -> f32 {
        self.scale_64 as f32 / 64.
    }
}
struct Entry<T> {
    value: T,
    bytes: usize,
    used: u64,
}
pub struct PreviewCache<T> {
    entries: HashMap<PreviewKey, Entry<T>>,
    bytes: usize,
    clock: u64,
    max_bytes: usize,
    max_entries: usize,
}
impl<T> PreviewCache<T> {
    pub fn new(max_bytes: usize, max_entries: usize) -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            clock: 0,
            max_bytes,
            max_entries,
        }
    }
    pub fn get(&mut self, key: &PreviewKey) -> Option<&T> {
        self.clock = self.clock.wrapping_add(1);
        let entry = self.entries.get_mut(key)?;
        entry.used = self.clock;
        Some(&entry.value)
    }
    pub fn contains(&self, key: &PreviewKey) -> bool {
        self.entries.contains_key(key)
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// Return every displaced value so its native/GPU resources can be released.
    pub fn insert(&mut self, key: PreviewKey, value: T, bytes: usize) -> Vec<T> {
        let mut removed = Vec::new();
        if bytes > self.max_bytes || self.max_entries == 0 {
            removed.push(value);
            return removed;
        }
        if let Some(old) = self.entries.remove(&key) {
            self.bytes -= old.bytes;
            removed.push(old.value);
        }
        while self.entries.len() >= self.max_entries || self.bytes > self.max_bytes - bytes {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.used)
                .map(|(k, _)| k.clone());
            let Some(oldest) = oldest else {
                break;
            };
            let old = self.entries.remove(&oldest).unwrap();
            self.bytes -= old.bytes;
            removed.push(old.value);
        }
        self.clock = self.clock.wrapping_add(1);
        self.bytes += bytes;
        self.entries.insert(
            key,
            Entry {
                value,
                bytes,
                used: self.clock,
            },
        );
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(name: &str) -> PreviewKey {
        PreviewKey::new(name, 2., 0xe2e5e9ff).unwrap()
    }
    #[test]
    fn recent_previews_survive_bounded_eviction() {
        let mut cache = PreviewCache::new(8, 3);
        assert!(cache.insert(key("A"), 1, 4).is_empty());
        cache.insert(key("B"), 2, 4);
        assert_eq!(cache.get(&key("A")), Some(&1));
        assert_eq!(cache.insert(key("C"), 3, 4), vec![2]);
        assert_eq!(cache.get(&key("B")), None);
        assert_eq!(cache.bytes(), 8);
    }
    #[test]
    fn failed_and_oversized_previews_cannot_grow_storage() {
        let mut cache = PreviewCache::new(8, 2);
        cache.insert(key("A"), None::<u8>, 0);
        cache.insert(key("B"), None, 0);
        assert_eq!(cache.insert(key("C"), None, 0), vec![None]);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.insert(key("Huge"), Some(7), 9), vec![Some(7)]);
        assert_eq!(cache.get(&key("Huge")), None);
        assert_eq!(cache.bytes(), 0);
    }
    #[test]
    fn replacement_accounts_for_storage_and_releases_previous_image() {
        let mut cache = PreviewCache::new(8, 3);
        cache.insert(key("A"), 1, 8);
        assert_eq!(cache.insert(key("A"), 2, 3), vec![1]);
        assert_eq!(cache.bytes(), 3);
        assert_eq!(cache.len(), 1);
    }
    #[test]
    fn theme_and_retina_scale_do_not_reuse_stale_pixels() {
        let original = key("Menlo");
        assert_ne!(original, PreviewKey::new("Menlo", 1., 0xe2e5e9ff).unwrap());
        assert_ne!(original, PreviewKey::new("Menlo", 2., 0x111417ff).unwrap());
        assert!(PreviewKey::new("Menlo", f32::NAN, 0).is_none());
        assert!(PreviewKey::new("Menlo", 0., 0).is_none());
        assert!(PreviewKey::new("Menlo", 8., 0).is_none());
    }
}
