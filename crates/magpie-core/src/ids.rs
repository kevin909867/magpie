use uuid::Uuid;

/// New UUIDv7 entity id, stored as canonical text.
///
/// Time-ordered ids keep B-tree inserts local and make records sortable by creation
/// time without a separate column.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// True when the value parses as a UUID we could have issued.
pub fn is_id(value: &str) -> bool {
    Uuid::parse_str(value).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_sortable() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert!(is_id(&a));
        assert!(a < b, "UUIDv7 should be lexicographically time ordered");
    }
}
