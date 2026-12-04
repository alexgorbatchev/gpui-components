use gpui_screenshots::{SceneInfo, Theme};

#[test]
fn column_tree_screenshot_uses_documentation_scene() {
    assert_eq!(
        super::screenshots().scenes_info(),
        [SceneInfo {
            name: "column_tree".into(),
            logical_width: 560.,
            logical_height: 380.,
            theme: Theme::Dark,
        }],
    );
}
