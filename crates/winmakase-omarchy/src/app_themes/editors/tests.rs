use super::*;

// Minimal excerpt of the pinned template. The border is deliberately the same colour.
const TEMPLATE: &str = r#"{
    "type": "dark",
    "colors": {
        "editor.background": "{{ background }}",
        "foreground": "{{ foreground }}",
        "editor.lineHighlightBackground": "{{ mix background foreground 6% }}",
        "editorLineNumber.foreground": "{{ muted }}",
        "panelTitle.inactiveForeground": "{{ muted }}",
        "activityBar.inactiveForeground": "{{ muted }}",
        "dropdown.border": "{{ muted }}"
    },
    "semanticTokenColors": {
        "comment": {"foreground": "{{ muted }}", "fontStyle":"italic"},
        "comment.documentation": {"foreground": "{{ muted }}"}
    },
    "tokenColors": [
        {"scope":"string", "settings":{"foreground":"{{ muted }}"}},
        {"scope":["comment","punctuation.definition.comment"], "settings":{"foreground":"{{ muted }}"}}
    ]
}"#;

#[test]
fn bundled_editor_contrast() {
    // Background, foreground, muted, first whole-percent mix reaching 3:1
    // on both editor surfaces, calculated independently from the bundled colours.
    for (bg, fg, muted, expected) in [
        ("#0a0b0c", "#d6d4cd", "#4d4f52", "#636466"), // anduril-bluechip
        ("#1e1e2e", "#cdd6f4", "#585b70", "#6e7289"), // catppuccin
        ("#eff1f5", "#4c4f69", "#acb0be", "#808397"), // catppuccin-latte
        ("#060B1E", "#ffcead", "#6d7db6", "#6d7db6"), // ethereal
        ("#2d353b", "#d3c6aa", "#475258", "#87877e"), // everforest
        ("#FFFCF0", "#100F0F", "#B7B5AC", "#8a8882"), // flexoki-light
        ("#282828", "#d4be98", "#665c54", "#867868"), // gruvbox
        ("#0B0C16", "#ddf7ff", "#2d3450", "#5b677e"), // hackerman
        ("#142620", "#dfede5", "#64887b", "#64887b"), // jade-horse
        ("#1f1f28", "#dcd7ba", "#54546D", "#73727f"), // kanagawa
        ("#0c0b0c", "#FAFCFB", "#584e51", "#6b6365"), // last-horizon
        ("#16242d", "#d6e2ee", "#304860", "#65798d"), // lumon
        ("#fafafa", "#212121", "#9e9e9e", "#888888"), // lupine
        ("#121212", "#bebebe", "#333333", "#686868"), // matte-black
        ("#222222", "#c2c2b0", "#666666", "#757572"), // miasma
        ("#2e3440", "#d8dee9", "#4c566a", "#808899"), // nord
        ("#05182e", "#f6dcac", "#2a6b78", "#3c757d"), // retro-82
        ("#2c2525", "#e6d9db", "#72696a", "#817879"), // ristretto
        ("#faf4ed", "#575279", "#cecacd", "#89849c"), // rose-pine
        ("#101315", "#cacccc", "#4b4e55", "#66686e"), // solitude
        ("#1c1c1e", "#f5f5f7", "#8e8e93", "#8e8e93"), // starship
        ("#1a1b26", "#a9b1d6", "#414868", "#656d8f"), // tokyo-night
        ("#000000", "#ffffff", "#7a7a7a", "#7a7a7a"), // vantablack
        ("#ffffff", "#000000", "#808080", "#808080"), // white
    ] {
        let colours = Colors::from([
            ("background".into(), bg.into()),
            ("foreground".into(), fg.into()),
            ("muted".into(), muted.into()),
        ]);
        let original = render(TEMPLATE, &colours).unwrap();
        let (pkg, _) = package(Path::new("fixture"), TEMPLATE, &colours).unwrap();
        if muted == expected {
            assert_eq!(pkg.body, original);
        }
        let mut want: Value = serde_json::from_str(&original).unwrap();
        for path in [
            "/colors/editorLineNumber.foreground",
            "/colors/panelTitle.inactiveForeground",
            "/colors/activityBar.inactiveForeground",
            "/semanticTokenColors/comment/foreground",
            "/semanticTokenColors/comment.documentation/foreground",
            "/tokenColors/1/settings/foreground",
        ] {
            *want.pointer_mut(path).unwrap() = json!(expected);
        }
        assert_eq!(
            serde_json::from_str::<Value>(&pkg.body).unwrap(),
            want,
            "{bg}"
        );
    }
}
