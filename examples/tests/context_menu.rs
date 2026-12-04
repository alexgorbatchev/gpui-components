use gpui_screenshots::{SceneInfo, Theme};

#[test]
fn context_menu_screenshot_uses_documentation_scene() {
    assert_eq!(
        super::screenshots().scenes_info(),
        [SceneInfo {
            name: "context_menu".into(),
            logical_width: 820.,
            logical_height: 280.,
            theme: Theme::Dark,
        }],
    );
}
