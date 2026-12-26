use crate::ascii;

/// An ordered list of header fields with case-insensitive names.
///
/// This is a plain vector, not a hash map. Requests carry a handful of headers,
/// so a scan is fast, and no key that a client picks can degrade it.
#[derive(Clone, Debug, Default)]
pub struct Headers {
    entries: Vec<(String, String)>,
}

impl Headers {
    pub fn new() -> Headers {
        Headers { entries: Vec::new() }
    }

    /// The first value of `name`.
    pub fn get(&self, name: &str) -> Option<&str> {
        let mut i = 0;
        while i < self.entries.len() {
            if ascii::eq_ignore_case(self.entries[i].0.as_bytes(), name.as_bytes()) {
                return Some(self.entries[i].1.as_str());
            }
            i += 1;
        }
        None
    }

    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Replaces every value of `name` with this one.
    pub fn set(&mut self, name: &str, value: &str) {
        self.remove(name);
        self.entries.push((String::from(name), String::from(value)));
    }

    /// Adds a value and keeps the ones that are already there.
    pub fn append(&mut self, name: &str, value: &str) {
        self.entries.push((String::from(name), String::from(value)));
    }

    pub fn remove(&mut self, name: &str) {
        let mut kept = Vec::new();
        let mut i = 0;
        while i < self.entries.len() {
            if !ascii::eq_ignore_case(self.entries[i].0.as_bytes(), name.as_bytes()) {
                kept.push(self.entries[i].clone());
            }
            i += 1;
        }
        self.entries = kept;
    }

    /// Every field, in the order that it arrived or was set.
    pub fn entries(&self) -> &[(String, String)] {
        self.entries.as_slice()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
