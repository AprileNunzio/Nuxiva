#[must_use]
pub fn map_coco(index: usize) -> Option<&'static str> {
    match index {
        0 => Some("person"),
        1 | 2 | 3 | 5 | 7 => Some("vehicle"),
        14..=23 => Some("animal"),
        24 | 26 | 28 => Some("package"),
        _ => None,
    }
}
