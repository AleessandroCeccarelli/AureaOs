use super::IdGenerator;

#[test]
fn ids_are_unique_and_never_empty() {
    let generator = IdGenerator::default();
    let first = generator.allocate();
    let second = generator.allocate();
    assert_ne!(first, second);
    assert!(!first.as_str().is_empty());
}
