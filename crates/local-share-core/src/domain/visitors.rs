use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a visitor counts as connected after its last request.
pub const CONNECTED_USER_WINDOW: Duration = Duration::from_secs(30);

/// Upper bound on tracked visitors, so a client cannot grow the map without limit.
const MAX_VISITORS: usize = 4096;

/// A visitor id is 32 lowercase hex characters.
const VISITOR_ID_LENGTH: usize = 32;

/// Tracks unique visitors seen inside a time window.
///
/// The website records one visitor id per browser and `count` reports how many
/// were active recently. Time is passed in, so the logic stays pure and testable.
#[derive(Debug, Default)]
pub struct VisitorRegistry {
    visitors: HashMap<String, Instant>,
}

impl VisitorRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark visitor `id` as active at `now`.
    ///
    /// Invalid ids are ignored. When the registry is full, the least recently
    /// seen visitor is dropped to make room.
    pub fn record(&mut self, id: &str, now: Instant) {
        if !is_valid_visitor_id(id) {
            return;
        }
        self.prune(now);
        if self.visitors.len() >= MAX_VISITORS && !self.visitors.contains_key(id) {
            self.remove_oldest();
        }
        self.visitors.insert(id.to_owned(), now);
    }

    /// Number of visitors active within [`CONNECTED_USER_WINDOW`] of `now`.
    pub fn count(&mut self, now: Instant) -> usize {
        self.prune(now);
        self.visitors.len()
    }

    /// Forget every visitor.
    pub fn clear(&mut self) {
        self.visitors.clear();
    }

    fn prune(&mut self, now: Instant) {
        self.visitors
            .retain(|_, seen| now.saturating_duration_since(*seen) < CONNECTED_USER_WINDOW);
    }

    fn remove_oldest(&mut self) {
        let oldest = self
            .visitors
            .iter()
            .min_by_key(|(_, seen)| **seen)
            .map(|(id, _)| id.clone());
        if let Some(id) = oldest {
            self.visitors.remove(&id);
        }
    }
}

/// Generate a random visitor id for a new browser.
pub fn new_visitor_id() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; VISITOR_ID_LENGTH / 2];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Check that `id` is a well-formed visitor id.
pub fn is_valid_visitor_id(id: &str) -> bool {
    id.len() == VISITOR_ID_LENGTH && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: u8) -> String {
        format!("{value:032x}")
    }

    #[test]
    fn counts_unique_visitors() {
        let mut registry = VisitorRegistry::new();
        let now = Instant::now();
        registry.record(&id(1), now);
        registry.record(&id(2), now);
        registry.record(&id(1), now);

        assert_eq!(registry.count(now), 2);
    }

    #[test]
    fn visitor_expires_after_the_window() {
        let mut registry = VisitorRegistry::new();
        let start = Instant::now();
        registry.record(&id(1), start);
        registry.record(&id(2), start);

        let later = start + CONNECTED_USER_WINDOW;
        assert_eq!(registry.count(later), 0);
    }

    #[test]
    fn active_visitor_stays_inside_the_window() {
        let mut registry = VisitorRegistry::new();
        let start = Instant::now();
        registry.record(&id(1), start);

        let later = start + CONNECTED_USER_WINDOW - Duration::from_secs(1);
        assert_eq!(registry.count(later), 1);
    }

    #[test]
    fn a_new_request_extends_the_window() {
        let mut registry = VisitorRegistry::new();
        let start = Instant::now();
        registry.record(&id(1), start);

        let refresh = start + Duration::from_secs(20);
        registry.record(&id(1), refresh);

        let later = start + Duration::from_secs(40);
        assert_eq!(registry.count(later), 1);
    }

    #[test]
    fn ignores_malformed_ids() {
        let mut registry = VisitorRegistry::new();
        let now = Instant::now();
        registry.record("", now);
        registry.record("not-hex", now);
        registry.record(&"z".repeat(32), now);

        assert_eq!(registry.count(now), 0);
    }

    #[test]
    fn clear_forgets_everyone() {
        let mut registry = VisitorRegistry::new();
        let now = Instant::now();
        registry.record(&id(1), now);
        registry.clear();

        assert_eq!(registry.count(now), 0);
    }

    #[test]
    fn generated_ids_are_valid_and_unique() {
        let first = new_visitor_id();
        let second = new_visitor_id();

        assert!(is_valid_visitor_id(&first));
        assert!(is_valid_visitor_id(&second));
        assert_ne!(first, second);
    }

    #[test]
    fn full_registry_drops_the_oldest_visitor() {
        let mut registry = VisitorRegistry::new();
        let start = Instant::now();
        for index in 0..MAX_VISITORS {
            registry.record(
                &format!("{index:032x}"),
                start + Duration::from_millis(index as u64),
            );
        }

        let newest = format!("{:032x}", MAX_VISITORS);
        registry.record(&newest, start + Duration::from_secs(5));

        assert_eq!(registry.count(start + Duration::from_secs(5)), MAX_VISITORS);
        assert!(!registry.visitors.contains_key(&format!("{:032x}", 0)));
        assert!(registry.visitors.contains_key(&newest));
    }
}
