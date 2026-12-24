use super::{expanded_after_category_click, sample_catalogs, top_category};

#[test]
fn clicking_a_child_category_keeps_its_parent_expanded_and_toggles_it_again() {
    let catalogs = sample_catalogs();
    let parent = 312;
    let child = 313;
    assert!(catalogs.iter().any(|node| node.id == parent && node.children.iter().any(|item| item.id == child)));
    assert_eq!(top_category(&catalogs, child), parent);
    assert_eq!(expanded_after_category_click(&catalogs, child, false, Some(parent)), Some(parent));
    assert_eq!(expanded_after_category_click(&catalogs, child, true, Some(parent)), None);
    assert_eq!(expanded_after_category_click(&catalogs, parent, false, None), Some(parent));
    assert_eq!(expanded_after_category_click(&catalogs, parent, true, Some(parent)), None);
    assert_eq!(expanded_after_category_click(&catalogs, child, true, Some(308)), Some(parent));
}
