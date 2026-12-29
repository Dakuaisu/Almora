//! `names_in_order.txt` is what Chrome's `localeCompare` makes of generated names
//! (`alm-app/tests/typing-parity.test.cjs` generates and sorts them again in Chrome).
use std::cmp::Ordering;

use alm_core::compare_names;

const IN_ORDER: &str = include_str!("names_in_order.txt");

#[test]
fn names_come_in_the_browsers_order() {
    let names: Vec<&str> = IN_ORDER.lines().collect();
    assert!(names.len() > 400, "{}", names.len());
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_ne!(sorted, names, "byte order is another order");
    sorted.sort_by(|a, b| compare_names(a, b));
    for (place, (got, want)) in sorted.iter().zip(&names).enumerate() {
        assert_eq!(got, want, "line {}", place + 1);
    }
    for (i, a) in names.iter().enumerate() {
        assert_eq!(compare_names(a, a), Ordering::Equal);
        for b in &names[i + 1..] {
            assert_eq!(compare_names(a, b), Ordering::Less, "{a:?} {b:?}");
            assert_eq!(compare_names(b, a), Ordering::Greater, "{b:?} {a:?}");
        }
    }
}

#[test]
fn small_letters_capitals_and_hindi_sort_as_a_person_reads_them() {
    let mut names = [
        "Zebra",
        "राम",
        "apple",
        "Apple",
        "10 Star",
        "ज़ीरा",
        "जीरा",
        "banana",
        "(Loose)",
        "Ápple",
    ];
    names.sort_by(|a, b| compare_names(a, b));
    assert_eq!(
        names,
        [
            "(Loose)",
            "10 Star",
            "apple",
            "Apple",
            "banana",
            "Zebra",
            "जीरा",
            "ज़ीरा",
            "राम",
            // Not covered: after everything else, always in the same place.
            "Ápple",
        ]
    );
}
