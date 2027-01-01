//! These tests never discover applications or use a real profile.
use super::*;
use crate::palette;

struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let temp = std::env::temp_dir().join(format!("wm-{name}-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        Self(temp)
    }

    fn paths(&self) -> (PathBuf, PathBuf) {
        (
            self.0.join("settings.json"),
            self.0.join("state/prior.json"),
        )
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn palette(bg: &str) -> Colors {
    let data = [
        ("background", bg),
        ("foreground", "#eff1f5"),
        ("muted", "#353535"),
        ("bright_foreground", "#ffffff"),
        ("selection", "#abcdef"),
        ("red", "#100001"),
        ("green", "#100002"),
        ("yellow", "#100003"),
        ("blue", "#100004"),
        ("magenta", "#100005"),
        ("cyan", "#100006"),
        ("bright_red", "#200001"),
        ("bright_green", "#200002"),
        ("bright_yellow", "#200003"),
        ("bright_blue", "#200004"),
        ("bright_magenta", "#200005"),
        ("bright_cyan", "#200006"),
    ];
    palette::resolve(
        data.into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        false,
    )
}

#[test]
fn alacritty_updates_only_its_import_and_preserves_a_later_edit() {
    let temp = Files::new("alacritty");
    let dir = temp.0.join("alacritty");
    let file = dir.join("omarchy.toml");
    let source = temp.0.join("alacritty.toml");
    let record = temp.0.join("state/alacritty.json");
    let sync = |on: bool| alacritty::sync(&dir, &record, on.then_some(source.as_path()));
    let dark = "[colors.primary]\nbackground = \"#1a1b26\"\n";
    fs::write(&source, dark).unwrap();
    sync(true).unwrap();
    assert!(!dir.exists());
    fs::create_dir(&dir).unwrap();
    let config = dir.join("alacritty.toml");
    let original = "general.import = ['omarchy.toml', 'personal.toml'] # keep both\n";
    fs::write(&config, original).unwrap();
    sync(true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), dark);
    let light = dark.replace("1a1b26", "eff1f5");
    fs::write(&source, &light).unwrap();
    sync(true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), light);
    sync(false).unwrap();
    assert!(!file.exists());
    sync(true).unwrap();
    fs::write(&file, "user edit").unwrap();
    sync(false).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "user edit");
    assert_eq!(fs::read_to_string(config).unwrap(), original);
}

#[test]
fn alacritty_never_imports_a_shell_or_another_config_from_a_theme() {
    let temp = Files::new("alacritty-data");
    let source = temp.0.join("alacritty.toml");
    for extra in [
        "[terminal.shell]\nprogram = 'bad'",
        "[general]\nimport = ['other.toml']",
        "[colors.cursor]\ntext = 'run me'",
    ] {
        fs::write(
            &source,
            format!("[colors.primary]\nbackground = '#111111'\n{extra}"),
        )
        .unwrap();
        assert!(alacritty::sync(&temp.0, &temp.0.join("record"), Some(&source)).is_err());
        assert!(!temp.0.join("omarchy.toml").exists());
    }
}

#[test]
fn obsidian_offers_local_themes_even_in_closed_vaults_and_never_changes_selection() {
    let temp = Files::new("vault-packages");
    let root = temp.0.join("Obsidian");
    fs::create_dir(&root).unwrap();
    let a = temp.0.join("Working");
    let b = temp.0.join("Closed");
    for vault in [&a, &b] {
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
    }
    let selection = a.join(".obsidian/appearance.json");
    let original = r#"{"cssTheme":"Omarchy","enabledCssSnippets":["notes"]}"#;
    fs::write(&selection, original).unwrap();
    let community = a.join(".obsidian/themes/Omarchy");
    fs::create_dir_all(&community).unwrap();
    let manifest = r#"{"name":"Omarchy","version":"1.8.0"}"#;
    fs::write(community.join("manifest.json"), manifest).unwrap();
    fs::write(community.join("theme.css"), "fixed colours").unwrap();
    let registry = root.join("obsidian.json");
    let vaults = serde_json::json!({"vaults":{
        "1111111111111111":{"path":a,"open":true},
        "2222222222222222":{"path":b}
    }});
    fs::write(&registry, vaults.to_string()).unwrap();
    let state = temp.0.join("state");
    let css = ".theme-dark,.theme-light { --background-primary: {{ background }}; }";
    let sync = |c: Option<&Colors>| obsidian::sync(&registry, &state, c.map(|v| (css, v)));
    let theme = |v: &Path| v.join(".obsidian/themes/Winmakase");
    for bg in ["#1a1b26", "#eff1f5"] {
        sync(Some(&palette(bg))).unwrap();
        for vault in [&a, &b] {
            let dir = theme(vault);
            assert_eq!(read_json(dir.join("manifest.json"))["name"], "Winmakase");
            assert!(
                fs::read_to_string(dir.join("theme.css"))
                    .unwrap()
                    .contains(bg)
            );
            assert!(!vault.join(".obsidian/snippets").exists());
        }
        assert_eq!(fs::read_to_string(&selection).unwrap(), original);
        assert!(!b.join(".obsidian/appearance.json").exists());
    }
    let edited = theme(&b).join("theme.css");
    fs::write(&edited, "my css").unwrap();
    sync(None).unwrap();
    assert!(!theme(&a).exists());
    assert_eq!(fs::read_to_string(edited).unwrap(), "my css");
    assert_eq!(fs::read_to_string(&selection).unwrap(), original);
    assert_eq!(
        fs::read_to_string(community.join("manifest.json")).unwrap(),
        manifest
    );
    assert_eq!(
        fs::read_to_string(community.join("theme.css")).unwrap(),
        "fixed colours"
    );
}

#[test]
fn obsidian_retires_only_recorded_15_files_on_upgrade_or_switch_off() {
    let temp = Files::new("vault-upgrade");
    let registry = temp.0.join("obsidian.json");
    let state = temp.0.join("state");
    fs::create_dir(&state).unwrap();
    let record = state.join("obsidian-1111111111111111.json");
    let themes = temp.0.join(".obsidian/themes");
    let old = themes.join("Omarchy");
    let new = themes.join("Winmakase");
    let vaults = serde_json::json!({"vaults":{"1111111111111111":{"path":temp.0}}});
    fs::write(&registry, vaults.to_string()).unwrap();
    let legacy = r#"{"name":"Omarchy","version":"1.0.0"}"#;
    let saved = serde_json::json!({"manifest":legacy,"body":"old css"});
    let seed = || {
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("manifest.json"), legacy).unwrap();
        fs::write(old.join("theme.css"), "old css").unwrap();
        fs::write(&record, saved.to_string()).unwrap();
    };
    let colours = palette("#1a1b26");
    let on = Some(("body { color: {{ foreground }}; }", &colours));
    seed();
    obsidian::sync(&registry, &state, on).unwrap();
    assert!(!old.exists());
    assert_eq!(read_json(new.join("manifest.json"))["name"], "Winmakase");
    obsidian::sync(&registry, &state, None).unwrap();
    assert!(!new.exists());

    seed();
    fs::write(old.join("theme.css"), "personal edit").unwrap();
    obsidian::sync(&registry, &state, None).unwrap();
    assert!(!old.join("manifest.json").exists());
    assert_eq!(
        fs::read_to_string(old.join("theme.css")).unwrap(),
        "personal edit"
    );
    assert!(!record.exists());

    seed();
    let community = r#"{"name":"Omarchy","version":"1.8.0"}"#;
    fs::write(old.join("manifest.json"), community).unwrap();
    fs::write(old.join("theme.css"), "fixed colours").unwrap();
    obsidian::sync(&registry, &state, on).unwrap();
    assert!(new.join("theme.css").exists());
    obsidian::sync(&registry, &state, None).unwrap();
    assert_eq!(
        fs::read_to_string(old.join("manifest.json")).unwrap(),
        community
    );
    assert_eq!(
        fs::read_to_string(old.join("theme.css")).unwrap(),
        "fixed colours"
    );
}

#[test]
fn obsidian_refuses_css_in_a_colour_and_preserves_a_users_theme() {
    let temp = Files::new("vault-collision");
    let registry = temp.0.join("obsidian.json");
    let vaults = serde_json::json!({"vaults":{"1111111111111111":{"path":temp.0}}});
    fs::write(&registry, vaults.to_string()).unwrap();
    let package = temp.0.join(".obsidian/themes/Winmakase");
    fs::create_dir_all(&package).unwrap();
    let body = package.join("theme.css");
    fs::write(&body, "my css").unwrap();
    let state = temp.0.join("state");
    let css = ".theme-dark { color: {{ foreground }}; }";
    let mut bad = palette("#1a1b26");
    bad.insert("foreground".into(), "red; } @import url(elsewhere);".into());
    assert!(obsidian::sync(&registry, &state, Some((css, &bad))).is_err());
    let _ = obsidian::sync(&registry, &state, Some((css, &palette("#1a1b26"))));
    assert_eq!(fs::read_to_string(body).unwrap(), "my css");
    assert!(!package.join("manifest.json").exists());
}

#[test]
fn editors_register_both_modes_and_restore_independent_names() {
    let temp = Files::new("editor-packages");
    let dark = palette("#1a1b26");
    let light = palette("#eff1f5");
    let mut versions = Vec::new();
    for (name, prior) in [("Code", Some("Personal")), ("Cursor", None)] {
        let dir = temp.0.join(name);
        let base = dir.join("extensions");
        fs::create_dir_all(&base).unwrap();
        let settings = dir.join("settings.json");
        let record = temp.0.join("state").join(name);
        let registry = base.join("extensions.json");
        let package = base.join("omarchy-theme");
        let choice = prior.map_or(String::new(), |s| {
            format!(r#""workbench.colorTheme":"{s}","#)
        });
        fs::write(
            &settings,
            format!("{{// retain me\n{choice}\"editor.fontSize\":17,}}"),
        )
        .unwrap();
        let other = r#"[{"identifier":{"id":"other.theme"},"version":"1.2.3"}]"#;
        fs::write(&registry, other).unwrap();
        let sync = |c: Option<&Colors>| {
            editors::sync(&settings, &base, &record, c.map(|v| (CODE_TEMPLATE, v)))
        };
        for (colours, mode, bg) in [(&dark, "vs-dark", "#1a1b26"), (&light, "vs", "#eff1f5")] {
            sync(Some(colours)).unwrap();
            let manifest = read_json(package.join("package.json"));
            let theme = &manifest["contributes"]["themes"][0];
            assert_eq!(manifest["displayName"], "Winmakase");
            assert_eq!(theme["label"], "Winmakase");
            assert_eq!(theme["uiTheme"], mode);
            assert_eq!(theme["_watch"], true);
            assert!(manifest.get("main").is_none());
            let path = package.join("themes/omarchy-color-theme.json");
            let content = read_json(path);
            assert_eq!(content["colors"]["editor.background"], bg);
            assert_eq!(content["semanticTokenColors"]["variable"], "#eff1f5");
            let list = read_json(&registry);
            assert_eq!(list[0]["identifier"]["id"], "other.theme");
            assert_eq!(list[1]["identifier"]["id"], "local.omarchy-theme");
            assert_eq!(list[1]["version"], manifest["version"]);
            versions.push(list[1]["version"].as_str().unwrap().to_owned());
            let text = fs::read_to_string(&settings).unwrap();
            assert!(text.contains("Winmakase") && text.contains("// retain me"));
            assert!(!text.contains("colorCustomizations"));
        }
        sync(None).unwrap();
        let restored = fs::read_to_string(&settings).unwrap();
        assert_eq!(restored.contains("workbench.colorTheme"), prior.is_some());
        assert!(restored.contains(prior.unwrap_or("editor.fontSize")));
        assert!(!package.exists() && !record.exists());
        assert_eq!(
            read_json(&registry),
            serde_json::from_str::<serde_json::Value>(other).unwrap()
        );
    }
    assert_ne!(versions[0], versions[1]);
    assert_eq!(versions[..2], versions[2..]);
}

const CODE_TEMPLATE: &str = r#"{"type":"{{ theme_type }}","colors":{"editor.background":"{{ background }}"},"semanticTokenColors":{"variable":"{{ foreground }}"}}"#;

fn read_json(path: impl AsRef<Path>) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn editors_distinguish_the_marketplace_omarchy_and_respect_its_selection() {
    let temp = Files::new("editor-names");
    let (settings, record) = temp.paths();
    let base = temp.0.join("extensions");
    let registry = base.join("extensions.json");
    let other = base.join("just-a-man.omarchy-theme-0.1.0");
    fs::create_dir_all(&other).unwrap();
    let manifest = other.join("package.json");
    let community = r#"{"contributes":{"themes":[{"label":"Omarchy"}]}}"#;
    fs::write(&manifest, community).unwrap();
    let entries = serde_json::json!([{"identifier":{"id":"just-a-man.omarchy-theme"},
        "relativeLocation":"just-a-man.omarchy-theme-0.1.0"}]);
    fs::write(&registry, entries.to_string()).unwrap();
    let colours = palette("#1a1b26");
    let on = Some((CODE_TEMPLATE, &colours));
    let sync = |theme| editors::sync(&settings, &base, &record, theme).unwrap();
    fs::write(&settings, "{}").unwrap();
    sync(on);
    let list = read_json(&registry);
    let selected = read_json(&settings)["workbench.colorTheme"].clone();
    let label = |index: usize| {
        let dir = base.join(list[index]["relativeLocation"].as_str().unwrap());
        read_json(dir.join("package.json"))["contributes"]["themes"][0]["label"].clone()
    };
    assert_eq!(label(0), "Omarchy");
    assert_ne!(label(0), selected);
    assert_eq!(label(1), selected);
    assert_eq!(selected, "Winmakase");
    let personal = r#"{"workbench.colorTheme":"Omarchy"}"#;
    fs::write(&settings, personal).unwrap();
    // A later pick, and the same pick already present on a fresh install.
    for _ in 0..2 {
        sync(on);
        assert_eq!(fs::read_to_string(&settings).unwrap(), personal);
        sync(None);
        assert_eq!(fs::read_to_string(&settings).unwrap(), personal);
        assert_eq!(read_json(&registry), entries);
        assert_eq!(fs::read_to_string(&manifest).unwrap(), community);
    }
}

#[test]
fn editors_migrate_only_a_choice_set_by_15_and_restore_its_original() {
    let temp = Files::new("editor-rename");
    let (settings, record) = temp.paths();
    let base = temp.0.join("extensions");
    let dir = base.join("omarchy-theme");
    let colours = palette("#1a1b26");
    let on = Some((CODE_TEMPLATE, &colours));
    let sync = |theme| editors::sync(&settings, &base, &record, theme).unwrap();
    let old = "{\n    \"workbench.colorTheme\": \"Omarchy\"\n}\n";
    let seed = |prior: Option<&str>, current: &str| {
        fs::create_dir_all(dir.join("themes")).unwrap();
        fs::create_dir_all(record.parent().unwrap()).unwrap();
        let manifest =
            r#"{"displayName":"Omarchy","contributes":{"themes":[{"label":"Omarchy"}]}}"#;
        fs::write(dir.join("package.json"), manifest).unwrap();
        fs::write(dir.join("themes/omarchy-color-theme.json"), "old").unwrap();
        fs::write(&settings, current).unwrap();
        fs::write(
            base.join("extensions.json"),
            r#"[{"identifier":{"id":"local.omarchy-theme"},"relativeLocation":"omarchy-theme"}]"#,
        )
        .unwrap();
        let saved = serde_json::json!({"choice":prior, "created_settings":prior.is_none(),
            "created_registry":true,"package":{"manifest":manifest,"body":"old"}});
        fs::write(&record, saved.to_string()).unwrap();
    };
    seed(Some("Personal"), old);
    sync(on);
    assert_eq!(read_json(&settings)["workbench.colorTheme"], "Winmakase");
    sync(None);
    assert_eq!(read_json(&settings)["workbench.colorTheme"], "Personal");
    seed(Some("Omarchy"), old);
    sync(on);
    assert_eq!(fs::read_to_string(&settings).unwrap(), old);
    assert_eq!(
        read_json(dir.join("package.json"))["displayName"],
        "Winmakase"
    );
    sync(None);
    assert_eq!(fs::read_to_string(&settings).unwrap(), old);
    seed(Some("Personal"), r#"{"workbench.colorTheme":"My pick"}"#);
    sync(on);
    sync(None);
    assert_eq!(read_json(&settings)["workbench.colorTheme"], "My pick");
    for upgrade in [false, true] {
        seed(None, old);
        if upgrade {
            sync(on);
        }
        sync(None);
        assert!(!settings.exists() && !record.exists() && !dir.exists());
    }
}

#[test]
fn editors_follow_and_remove_after_code_rewrites_the_registry() {
    use serde_json::json;
    let temp = Files::new("editor-registry");
    let (settings, record) = temp.paths();
    let base = temp.0.join("extensions");
    let registry = base.join("extensions.json");
    fs::write(&settings, "{}").unwrap();
    let sync = |c: Option<&Colors>| {
        editors::sync(&settings, &base, &record, c.map(|v| (CODE_TEMPLATE, v)))
    };
    sync(Some(&palette("#1a1b26"))).unwrap();
    let left = json!({"identifier":{"id":"other.one"},"metadata":{"pinned":true}});
    let right = json!({"identifier":{"id":"other.two"},"version":"4.2.0"});
    let rewrite = |i: usize| {
        let mut entry = read_json(&registry)[i].take();
        entry["identifier"]["id"] = json!("Local.Omarchy-Theme");
        entry["location"]["_sep"] = json!(1);
        // Put metadata first, ahead of the original fields.
        let fields = entry.to_string();
        let text = format!(
            r#"[{left},{{"metadata":{{"installedTimestamp":42}},{},{right}]"#,
            &fields[1..]
        );
        fs::write(&registry, text).unwrap();
    };
    rewrite(0);
    sync(Some(&palette("#eff1f5"))).unwrap();
    let file = base.join("omarchy-theme/themes/omarchy-color-theme.json");
    assert_eq!(read_json(file)["colors"]["editor.background"], "#eff1f5");
    let list = read_json(&registry);
    assert_eq!(list[0], left);
    assert_eq!(list[2], right);
    rewrite(1);
    sync(None).unwrap();
    assert_eq!(read_json(registry), json!([left, right]));
    assert!(!base.join("omarchy-theme").exists());
}

#[test]
fn editors_leave_an_unclaimed_or_relocated_registration_alone() {
    let temp = Files::new("editor-collision");
    let (settings, record) = temp.paths();
    let base = temp.0.join("extensions");
    let registry = base.join("extensions.json");
    fs::create_dir(&base).unwrap();
    fs::write(&settings, "{}").unwrap();
    let dark = palette("#1a1b26");
    let sync = |on: bool| {
        editors::sync(
            &settings,
            &base,
            &record,
            on.then_some((CODE_TEMPLATE, &dark)),
        )
    };
    let other =
        r#"[{"identifier":{"id":"local.omarchy-theme"},"relativeLocation":"omarchy-theme"}]"#;
    fs::write(&registry, other).unwrap();
    assert!(sync(true).is_err());
    assert!(!record.exists());
    assert_eq!(fs::read_to_string(&registry).unwrap(), other);
    fs::write(&registry, "[]").unwrap();
    sync(true).unwrap();
    let moved = other.replace(":\"omarchy-theme\"", ":\"different-folder\"");
    fs::write(&registry, &moved).unwrap();
    assert!(sync(true).is_err());
    sync(false).unwrap();
    assert_eq!(fs::read_to_string(registry).unwrap(), moved);
}

#[test]
fn editors_never_create_a_profile_and_restore_a_missing_settings_file() {
    let temp = Files::new("editor-first-run");
    let dir = temp.0.join("User");
    let file = dir.join("settings.json");
    let base = temp.0.join("extensions");
    let record = temp.0.join("state/code-package.json");
    let dark = palette("#1a1b26");
    let sync =
        |on: bool| editors::sync(&file, &base, &record, on.then_some((CODE_TEMPLATE, &dark)));
    sync(true).unwrap();
    assert!(!dir.exists() && !base.exists());
    fs::create_dir(&dir).unwrap();
    sync(true).unwrap();
    assert_eq!(read_json(&file)["workbench.colorTheme"], "Winmakase");
    sync(false).unwrap();
    assert!(!file.exists() && !base.join("extensions.json").exists());
}

#[test]
fn editors_keep_later_choices_and_reject_noncolours_and_package_collisions() {
    let temp = Files::new("editor-protection");
    let (settings, record) = temp.paths();
    let base = temp.0.join("extensions");
    fs::create_dir(&base).unwrap();
    fs::write(&settings, "{}").unwrap();
    let sync = |c: Option<&Colors>| {
        editors::sync(&settings, &base, &record, c.map(|v| (CODE_TEMPLATE, v)))
    };
    let mut bad = palette("#1a1b26");
    bad.insert("foreground".into(), r#"red","include":"other"#.into());
    assert!(sync(Some(&bad)).is_err());
    let dark = palette("#1a1b26");
    let dir = base.join("omarchy-theme");
    fs::create_dir(&dir).unwrap();
    let _ = sync(Some(&dark));
    assert!(!record.exists() && !dir.join("package.json").exists());
    fs::remove_dir(&dir).unwrap();
    sync(Some(&dark)).unwrap();
    fs::write(&settings, r#"{"workbench.colorTheme":"Mine"}"#).unwrap();
    sync(Some(&palette("#eff1f5"))).unwrap();
    let body = dir.join("themes/omarchy-color-theme.json");
    fs::write(&body, "my edits").unwrap();
    sync(None).unwrap();
    assert_eq!(read_json(settings)["workbench.colorTheme"], "Mine");
    assert_eq!(fs::read_to_string(body).unwrap(), "my edits");
}

#[test]
fn claude_uses_the_windows_profile_or_explicit_local_config_never_session_home() {
    let vars = |custom: &str| {
        vec![
            ("HOME".into(), "C:/session".into()),
            ("USERPROFILE".into(), "C:/profile".into()),
            ("Claude_Config_Dir".into(), custom.into()),
        ]
    };
    assert_eq!(
        claude::config(vars("")),
        Some(PathBuf::from("C:/profile/.claude"))
    );
    assert_eq!(
        claude::config(vars("D:/other")),
        Some(PathBuf::from("D:/other"))
    );
    assert_eq!(claude::config(vars("../relative")), None);
    assert_eq!(claude::config(vars("//remote/share")), None);
}

#[test]
fn claude_offers_the_rendered_theme_and_gives_back_only_its_own_file() {
    let temp = Files::new("claude");
    let dir = temp.0.join("private config");
    let file = dir.join("themes/omarchy.json");
    let source = temp.0.join("claude.json");
    let record = temp.0.join("state/claude.json");
    let sync = |on: bool| claude::sync(&dir, &record, on.then_some(source.as_path()));
    let dark = r##"{"name":"Omarchy","base":"dark","overrides":{"text":"#ffffff"}}"##;
    let light = dark.replace("dark", "light").replace("#ffffff", "#112233");
    fs::write(&source, dark).unwrap();
    sync(true).unwrap();
    assert!(!dir.exists());
    fs::create_dir(&dir).unwrap();
    let settings = dir.join("settings.json");
    fs::write(&settings, r#"{"theme":"light"}"#).unwrap();
    sync(true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), dark);
    fs::write(&source, &light).unwrap();
    sync(true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), light);
    fs::remove_file(&source).unwrap();
    sync(false).unwrap();
    assert!(!file.exists() && !record.exists());
    assert_eq!(
        fs::read_to_string(settings).unwrap(),
        r#"{"theme":"light"}"#
    );
}

#[test]
fn claude_respects_existing_edited_and_deleted_themes_and_rejects_non_colours() {
    let temp = Files::new("claude-user");
    let file = temp.0.join("themes/omarchy.json");
    let source = temp.0.join("claude.json");
    let record = temp.0.join("state/claude.json");
    let sync = |on: bool| claude::sync(&temp.0, &record, on.then_some(source.as_path()));
    fs::write(
        &source,
        r#"{"name":"Omarchy","base":"dark","overrides":{"text":"run me"}}"#,
    )
    .unwrap();
    assert!(sync(true).is_err());
    assert!(!file.exists());
    fs::write(
        &source,
        r##"{"name":"Omarchy","base":"dark","overrides":{"text":"#abcdef"}}"##,
    )
    .unwrap();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "mine").unwrap();
    sync(true).unwrap();
    sync(false).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "mine");
    fs::remove_file(&file).unwrap();
    sync(true).unwrap();
    fs::write(&file, "later").unwrap();
    sync(true).unwrap();
    sync(false).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "later");
    fs::remove_file(&file).unwrap();
    sync(true).unwrap();
    fs::remove_file(&file).unwrap();
    sync(true).unwrap();
    assert!(!file.exists());
    sync(false).unwrap();
    assert!(!record.exists() && !temp.0.join("settings.json").exists());
}

#[test]
fn a_pending_muxel_follower_cannot_undo_give_back() {
    let temp = Files::new("muxel-off");
    let file = temp.0.join("muxel.json");
    let active = std::cell::Cell::new(true);
    muxel::sync(
        &file,
        || muxel::action(true, active.get()),
        || palette("#111111"),
        || {
            active.set(false);
            Ok((0, br#"{"source":"settings","following":null}"#.to_vec()))
        },
        |_| panic!("restored a cleared override"),
    )
    .unwrap();
    assert!(!file.exists());
}

#[test]
fn muxel_follows_the_desk_at_reply_time() {
    let temp = Files::new("muxel-order");
    let file = temp.0.join("muxel.json");
    let desk = std::cell::Cell::new("#111111");
    muxel::sync(
        &file,
        || muxel::Action::Follow,
        || palette(desk.get()),
        || {
            desk.set("#222222");
            Ok((0, br#"{"source":"settings","following":null}"#.to_vec()))
        },
        |_| true,
    )
    .unwrap();
    assert_eq!(
        read_json(file)["themes"][0]["colors"]["background"],
        "#222222"
    );
}

#[test]
fn muxel_skips_old_clients_and_other_overrides_without_writing() {
    let temp = Files::new("muxel-status");
    let file = temp.0.join("muxel.json");
    let c = palette("#1a1b26");
    let try_change = |code, reply: &[u8]| {
        muxel::checked_change(&file, Some(&c), (code, reply), |_| {
            panic!("unexpected mutation")
        })
    };
    try_change(2, b"").unwrap();
    try_change(
        0,
        br#"{"source":"bundled","following":{"source":"bundled","name":"Mine"}}"#,
    )
    .unwrap();
    try_change(
        0,
        br#"{"source":"file","following":{"source":"file","path":"elsewhere","name":"Winmakase"}}"#,
    )
    .unwrap();
    assert!(try_change(1, br#"{"code":"control_disabled"}"#).is_err());
    assert!(try_change(0, br#"{"source":"settings"}"#).is_err());
    assert!(!file.exists());
}

#[test]
fn muxel_settings_choice_survives_later_switches_and_cleanup() {
    let temp = Files::new("muxel-settings");
    let file = temp.0.join("muxel.json");
    let settings = (0, br#"{"source":"settings","following":null}"#.as_slice());
    let ours = serde_json::json!({"source":"file","following":{"source":"file","path":file,"name":"Winmakase"}}).to_string();
    let dark = palette("#1a1b26");
    let light = palette("#eff1f5");
    muxel::checked_change(&file, Some(&dark), settings, |_| true).unwrap();
    let first = fs::read(&file).unwrap();
    muxel::checked_change(&file, Some(&light), (0, ours.as_bytes()), |_| true).unwrap();
    let last = fs::read(&file).unwrap();
    assert_ne!(first, last);
    for _ in 0..2 {
        muxel::checked_change(&file, Some(&dark), settings, |_| panic!("reclaimed theme")).unwrap();
        assert_eq!(fs::read(&file).unwrap(), last);
    }
    muxel::checked_change(&file, None, settings, |_| panic!("cleared user choice")).unwrap();
    assert!(!file.exists());
}

#[test]
fn muxel_rereads_one_file_and_keeps_the_last_accepted_palette() {
    let temp = Files::new("muxel");
    let file = temp.0.join("state with spaces/muxel.json");
    muxel::change_theme(&file, None, |_| panic!("cleared an unrelated choice")).unwrap();
    let mut calls = 0;
    for (bg, mode) in [
        ("#1a1b26", "dark"),
        ("#eff1f5", "light"),
        ("#eff1f5", "light"),
    ] {
        muxel::change_theme(&file, Some(&palette(bg)), |args| {
            calls += 1;
            assert_eq!(
                args,
                [
                    "ctl",
                    "theme",
                    "--file",
                    file.to_str().unwrap(),
                    "Winmakase"
                ]
            );
            let bytes = fs::read(&file).unwrap();
            assert!(bytes.len() <= 1024 * 1024);
            let set: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let t = &set["themes"][0];
            assert_eq!(t["name"], "Winmakase");
            assert_eq!(t["mode"], mode);
            assert_eq!(t["colors"]["background"], bg);
            assert_eq!(t["colors"]["base.magenta"], "#100005");
            assert_eq!(t["colors"]["base.magenta.light"], "#200005");
            true
        })
        .unwrap();
    }
    assert_eq!(calls, 3);
    let accepted = fs::read(&file).unwrap();
    for request in [Some(&palette("#282828")), None] {
        assert!(muxel::change_theme(&file, request, |_| false).is_err());
        assert_eq!(fs::read(&file).unwrap(), accepted);
    }
    muxel::change_theme(&file, None, |args| {
        assert_eq!(args, ["ctl", "theme", "--clear"]);
        true
    })
    .unwrap();
    assert!(!file.exists());
    muxel::change_theme(&file, None, |_| panic!("cleared twice")).unwrap();
}

#[test]
fn a_late_muxel_reply_cannot_erase_a_newer_palette() {
    let temp = Files::new("muxel-late");
    let file = temp.0.join("muxel.json");
    for request in [Some(&palette("#1a1b26")), None] {
        fs::write(&file, "old").unwrap();
        let result = muxel::change_theme(&file, request, |_| {
            fs::write(&file, "newer").unwrap();
            request.is_none()
        });
        assert_eq!(result.is_ok(), request.is_none());
        assert_eq!(fs::read_to_string(&file).unwrap(), "newer");
    }
}

#[test]
fn muxel_never_receives_theme_commands_or_keeps_a_refused_first_file() {
    let temp = Files::new("muxel-refused");
    let file = temp.0.join("muxel.json");
    let mut c = palette("#1a1b26");
    assert!(muxel::change_theme(&file, Some(&c), |_| false).is_err());
    assert!(!file.exists());
    c.insert("red".into(), "--clear".into());
    assert!(
        muxel::change_theme(&file, Some(&c), |_| panic!("invalid colour reached ctl")).is_err()
    );
    assert!(!file.exists());
}

// Reduced to the generated entries from signed 17, before and after Windows
// Terminal 1.18.10301.0 saved Everforest. Give the old record a prior choice.
fn terminal_rewrite(record: &Path) -> serde_json::Value {
    let scheme = r##"{
            "name": "Winmakase", "background": "#2d353b",
            "foreground": "#d3c6aa", "cursorColor": "#d3c6aa",
            "selectionBackground": "#3d484d", "black": "#2d353b",
            "red": "#e67e80", "green": "#a7c080", "yellow": "#dbbc7f",
            "blue": "#7fbbb3", "purple": "#d699b6", "cyan": "#83c092",
            "white": "#d3c6aa", "brightBlack": "#475258",
            "brightRed": "#e67e80", "brightGreen": "#a7c080",
            "brightYellow": "#dbbc7f", "brightBlue": "#7fbbb3",
            "brightPurple": "#d699b6", "brightCyan": "#83c092",
            "brightWhite": "#d3c6aa"
        }"##;
    let theme = r##"{
            "name": "Winmakase",
            "tabRow": {"background": "#2d353b", "unfocusedBackground": "#2d353b"},
            "tab": {"background": "terminalBackground"}
        }"##;
    let old = serde_json::json!({
        "theme": "dark", "scheme": {"light": "Vintage", "dark": "Campbell"},
        "written": [scheme, theme]
    });
    fs::create_dir_all(record.parent().unwrap()).unwrap();
    fs::write(record, old.to_string()).unwrap();
    serde_json::json!({
        "theme": "Winmakase", "profiles": {"defaults": {"colorScheme": "Winmakase"}},
        "schemes": [{
            "background": "#2D353B", "black": "#2D353B", "blue": "#7FBBB3",
            "brightBlack": "#475258", "brightBlue": "#7FBBB3",
            "brightCyan": "#83C092", "brightGreen": "#A7C080",
            "brightPurple": "#D699B6", "brightRed": "#E67E80",
            "brightWhite": "#D3C6AA", "brightYellow": "#DBBC7F",
            "cursorColor": "#D3C6AA", "cyan": "#83C092",
            "foreground": "#D3C6AA", "green": "#A7C080", "name": "Winmakase",
            "purple": "#D699B6", "red": "#E67E80",
            "selectionBackground": "#3D484D", "white": "#D3C6AA",
            "yellow": "#DBBC7F"
        }],
        "themes": [{
            "name": "Winmakase",
            "tab": {
                "background": "terminalBackground",
                "showCloseButton": "always",
                "unfocusedBackground": null
            },
            "tabRow": {"background": "#2D353BFF", "unfocusedBackground": "#2D353BFF"}
        }]
    })
}

#[test]
fn terminal_rewrite_resumes_from_an_old_record_and_keeps_added_fields() {
    let temp = Files::new("terminal-rewrite");
    let (file, record) = temp.paths();
    let mut terminal = terminal_rewrite(&record);
    terminal["themes"][0]["window"] = serde_json::json!({"applicationTheme": "dark"});
    terminal["schemes"][0]["extra"] = true.into();
    for bg in ["#abcdef", "#123456"] {
        fs::write(&file, terminal.to_string()).unwrap();
        windows_terminal::edit(&file, &record, Some(&palette(bg))).unwrap();
        let mut now = read_json(&file);
        assert_eq!(now["schemes"][0]["background"], bg);
        assert_eq!(now["schemes"][0]["extra"], true);
        let theme = &now["themes"][0];
        assert_eq!(theme["tabRow"]["background"], bg);
        assert_eq!(theme["tabRow"]["unfocusedBackground"], bg);
        assert_eq!(theme["tab"], terminal["themes"][0]["tab"]);
        assert_eq!(theme["window"], terminal["themes"][0]["window"]);
        // The next save can change a field we never owned.
        now["themes"][0]["tab"]["showCloseButton"] = "never".into();
        terminal = now;
    }
    windows_terminal::edit(&file, &record, None).unwrap();
    assert_eq!(read_json(&file)["theme"], "dark");
    assert!(!record.exists());
}

#[test]
fn terminal_rewrite_returns_the_prior_choices_even_before_another_switch() {
    let temp = Files::new("terminal-restore");
    let (file, record) = temp.paths();
    fs::write(&file, terminal_rewrite(&record).to_string()).unwrap();
    // Both switch-off and uninstall call edit with no palette.
    windows_terminal::edit(&file, &record, None).unwrap();
    let now = read_json(&file);
    assert_eq!(now["theme"], "dark");
    let choice = &now["profiles"]["defaults"]["colorScheme"];
    assert_eq!(choice["light"], "Vintage");
    assert_eq!(choice["dark"], "Campbell");
    assert!(now["themes"].as_array().unwrap().is_empty());
    assert!(now["schemes"].as_array().unwrap().is_empty());
    assert!(!record.exists());
}

#[test]
fn terminal_rewrite_respects_edits_and_missing_fields() {
    let temp = Files::new("terminal-edits");
    let (file, record) = temp.paths();
    let terminal = terminal_rewrite(&record).to_string();
    let saved = fs::read(&record).unwrap();
    for changed in [
        terminal.replace("#E67E80", "#abcdef"),
        terminal.replace("#2D353BFF", "#2D353BFE"),
        terminal.replace("terminalBackground", "TerminalBackground"),
        terminal.replace(r##","unfocusedBackground":"#2D353BFF""##, ""),
        terminal.replace(r#""tabRow":{"#, r##""tabRow":{"background":"#111111","##),
    ] {
        assert_ne!(changed, terminal);
        fs::write(&file, &changed).unwrap();
        for action in [Some(&palette("#abcdef")), None] {
            assert!(windows_terminal::edit(&file, &record, action).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), changed);
            assert_eq!(fs::read(&record).unwrap(), saved);
        }
    }
}

#[test]
fn terminal_switches_twice_and_gives_back_the_original_pair() {
    let temp = Files::new("terminal");
    let (file, record) = temp.paths();
    let keep = r#""list": [{"name": "PowerShell", "colorScheme": "Vintage",}],"#;
    let fixture = format!(
        "\u{feff}{{\r\n  // keep this\r\n  \"profiles\": {{\"defaults\": {{\"colorScheme\": {{\"dark\":\"Campbell\",\"light\":\"One Half Light\"}}}}, {keep}}},\r\n  \"theme\": \"dark\", // chosen\r\n  \"unknown\": 1,\r\n}}\r\n"
    );
    fs::write(&file, &fixture).unwrap();
    let mut saved = None;
    for bg in ["#1a1b26", "#eff1f5"] {
        windows_terminal::edit(&file, &record, Some(&palette(bg))).unwrap();
        let mut before: serde_json::Value =
            serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        before.as_object_mut().unwrap().remove("written");
        assert_eq!(saved.get_or_insert_with(|| before.clone()), &before);
        let now = fs::read_to_string(&file).unwrap();
        assert!(now.starts_with("\u{feff}{\r\n  // keep this\r\n"));
        assert!(!now.replace("\r\n", "").contains('\n'));
        assert!(now.contains(keep) && now.contains("// chosen"));
        let root = parse(now.trim_start_matches('\u{feff}'))
            .unwrap()
            .object_value()
            .unwrap();
        let schemes = root.array_value("schemes").unwrap().elements();
        assert_eq!(schemes.len(), 1);
        let scheme = schemes[0].as_object().unwrap();
        let read = |obj: &CstObject, key| {
            obj.get(key)
                .unwrap()
                .value()
                .unwrap()
                .as_string_lit()
                .unwrap()
                .decoded_value()
                .unwrap()
        };
        assert_eq!(scheme.properties().len(), 21);
        assert_eq!(read(&scheme, "background"), bg);
        assert_eq!(read(&scheme, "brightPurple"), "#200005");
        let themes = root.array_value("themes").unwrap().elements();
        assert_eq!(themes.len(), 1);
        let strip = themes[0]
            .as_object()
            .unwrap()
            .object_value("tabRow")
            .unwrap();
        assert_eq!(read(&strip, "background"), bg);
        assert_eq!(read(&strip, "unfocusedBackground"), bg);
        assert_eq!(read(&root, "theme"), "Winmakase");
        let profiles = root.object_value("profiles").unwrap();
        assert_eq!(
            read(&profiles.object_value("defaults").unwrap(), "colorScheme"),
            "Winmakase"
        );
    }
    let now = fs::read_to_string(&file).unwrap();
    fs::write(&file, now.replace("\"unknown\": 1", "\"unknown\": 9")).unwrap();
    windows_terminal::edit(&file, &record, None).unwrap();
    let returned = fs::read_to_string(&file).unwrap();
    assert!(returned.contains("\"theme\": \"dark\""));
    assert!(returned.contains("One Half Light") && returned.contains("Campbell"));
    assert!(returned.contains(keep) && returned.contains("\"unknown\": 9"));
    assert!(!returned.contains("Winmakase") && !record.exists());
}

#[test]
fn a_missing_selector_goes_away_and_a_later_choice_stays() {
    let temp = Files::new("missing");
    let (file, record) = temp.paths();
    fs::write(&file, "{}").unwrap();
    windows_terminal::edit(&file, &record, Some(&palette("#111111"))).unwrap();
    let changed = change(&fs::read_to_string(&file).unwrap(), |obj| {
        set(obj, "theme", "light".into());
        Ok(())
    })
    .unwrap();
    fs::write(&file, changed).unwrap();
    windows_terminal::edit(&file, &record, None).unwrap();
    let now = fs::read_to_string(&file).unwrap();
    assert!(now.contains("light") && !now.contains("Winmakase") && !now.contains("colorScheme"));
}

#[test]
fn malformed_settings_or_an_existing_scheme_never_get_overwritten() {
    let temp = Files::new("invalid");
    let (file, record) = temp.paths();
    for text in [
        r#"{"theme":"dark" "x":1}"#,
        r#"{"theme":"a","theme":"b"}"#,
        r#"{"profiles":[]}"#,
        r#"{"schemes":[{"name":"Winmakase"}]}"#,
    ] {
        fs::write(&file, text).unwrap();
        assert!(windows_terminal::edit(&file, &record, Some(&palette("#123456"))).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
        assert!(!record.exists());
    }
    fs::write(&file, "{}").unwrap();
    assert!(windows_terminal::edit(&file, &record, Some(&palette("not a colour"))).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
}

#[test]
fn giving_back_after_terminal_reset_does_not_recreate_our_settings() {
    let temp = Files::new("reset");
    let (file, record) = temp.paths();
    fs::write(&file, "{}").unwrap();
    windows_terminal::edit(&file, &record, Some(&palette("#282828"))).unwrap();
    let reset = r#"{"theme":"light", "copyOnSelect":true}"#;
    fs::write(&file, reset).unwrap();
    windows_terminal::edit(&file, &record, None).unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), reset);
    assert!(!record.exists());
}

#[test]
fn reset_then_reapply_returns_the_reset_choice() {
    let temp = Files::new("fresh");
    let (file, record) = temp.paths();
    fs::write(&file, r#"{"theme":"dark"}"#).unwrap();
    windows_terminal::edit(&file, &record, Some(&palette("#111111"))).unwrap();
    fs::write(&file, r#"{"theme":"light"}"#).unwrap();
    windows_terminal::edit(&file, &record, Some(&palette("#222222"))).unwrap();
    windows_terminal::edit(&file, &record, None).unwrap();
    let now = fs::read_to_string(file).unwrap();
    assert!(now.contains("light") && !now.contains("dark"));
}

#[test]
fn a_replacement_with_the_same_names_is_left_alone() {
    let temp = Files::new("reused");
    let (file, record) = temp.paths();
    fs::write(&file, "{}").unwrap();
    windows_terminal::edit(&file, &record, Some(&palette("#111111"))).unwrap();
    let other =
        r##"{"themes":[{"name":"Winmakase"}],"schemes":[{"name":"Winmakase","red":"#abcdef"}]}"##;
    fs::write(&file, other).unwrap();
    for action in [Some(&palette("#222222")), None] {
        let _ = windows_terminal::edit(&file, &record, action);
        assert_eq!(fs::read_to_string(&file).unwrap(), other);
    }
}

#[test]
fn terminal_follows_only_the_selectors_the_user_left_with_us() {
    let temp = Files::new("terminal-choice");
    let (file, record) = temp.paths();
    let original = r#"{"theme":"dark","profiles":{"defaults":{"colorScheme":"Vintage"}}}"#;
    for edit_theme in [true, false] {
        fs::write(&file, original).unwrap();
        windows_terminal::edit(&file, &record, Some(&palette("#111111"))).unwrap();
        let changed = change(&fs::read_to_string(&file).unwrap(), |obj| {
            if edit_theme {
                set(obj, "theme", "light".into());
            } else {
                let defaults = obj
                    .object_value("profiles")
                    .unwrap()
                    .object_value("defaults")
                    .unwrap();
                defaults.get("colorScheme").unwrap().remove();
            }
            Ok(())
        })
        .unwrap();
        fs::write(&file, changed).unwrap();
        windows_terminal::edit(&file, &record, Some(&palette("#222222"))).unwrap();
        let now = read_json(&file);
        let defaults = &now["profiles"]["defaults"];
        if edit_theme {
            assert_eq!(now["theme"], "light");
            assert_eq!(defaults["colorScheme"], "Winmakase");
            assert_eq!(now["schemes"][0]["background"], "#222222");
        } else {
            assert!(defaults.get("colorScheme").is_none());
            assert_eq!(now["theme"], "Winmakase");
            assert_eq!(now["themes"][0]["tabRow"]["background"], "#222222");
        }
        windows_terminal::edit(&file, &record, None).unwrap();
        let off = read_json(&file);
        if edit_theme {
            assert_eq!(off["theme"], "light");
            assert_eq!(off["profiles"]["defaults"]["colorScheme"], "Vintage");
        } else {
            assert_eq!(off["theme"], "dark");
            assert!(off["profiles"]["defaults"].get("colorScheme").is_none());
        }
    }
}

#[test]
fn an_unreported_link_count_does_not_block_a_settings_change() {
    assert!(check_links(0).is_ok());
}

#[test]
fn settings_with_multiple_hard_links_are_left_together() {
    let temp = Files::new("hard-links");
    let (file, record) = temp.paths();
    let target = temp.0.join("personal.json");
    fs::write(&target, "{}").unwrap();
    fs::hard_link(&target, &file).unwrap();
    assert!(windows_terminal::edit(&file, &record, Some(&palette("#123456"))).is_err());
    assert!(!record.exists());
    assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
    fs::write(&target, "changed").unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "changed");
}

#[test]
fn settings_symlink_stays_in_place_on_change_and_restore() {
    let temp = Files::new("symlink");
    let (file, record) = temp.paths();
    let target = temp.0.join("personal.json");
    fs::write(&target, r#"{"theme":"light"}"#).unwrap();
    if let Err(e) = std::os::windows::fs::symlink_file("personal.json", &file) {
        if e.raw_os_error() == Some(1314) {
            eprintln!("symlink creation unavailable to this user");
            return;
        }
        panic!("symlink setup failed: {:?}", e.kind());
    }
    windows_terminal::edit(&file, &record, Some(&palette("#123456"))).unwrap();
    assert_eq!(fs::read_link(&file).unwrap(), Path::new("personal.json"));
    assert_eq!(read_json(&target)["theme"], "Winmakase");
    windows_terminal::edit(&file, &record, None).unwrap();
    assert!(file.is_symlink());
    assert_eq!(read_json(target)["theme"], "light");
}

#[test]
fn refreshing_the_current_theme_also_updates_programs() {
    // Give the command a private session without changing the test process's environment.
    const CHILD: &str = "WINMAKASE_TEST_REFRESH";
    if std::env::var_os(CHILD).is_some() {
        assert!(std::env::var_os(launch::DRY_RUN).is_some());
        theme::refresh(&[]).unwrap();
        return;
    }
    let temp = Files::new("theme-refresh");
    let state = temp.0.join(".local/state");
    let current = state.join("omarchy/current");
    let source = temp.0.join("themes/test");
    for dir in [&source, &current, &state.join("winmakase")] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(current.join("theme.name"), "test").unwrap();
    fs::write(source.join("colors.toml"), "background = \"#232323\"").unwrap();
    fs::write(state.join("winmakase/apps-look.json"), "{}").unwrap();
    let trace = temp.0.join("commands");
    let status = winmakase_start::quiet(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "app_themes::tests::refreshing_the_current_theme_also_updates_programs",
        ])
        .env_clear()
        .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
        .env("HOME", &temp.0)
        .env("OMARCHY_PATH", &temp.0)
        .env("XDG_RUNTIME_DIR", &temp.0)
        .env(launch::DRY_RUN, &trace)
        .env(CHILD, "1")
        .status()
        .unwrap();
    assert!(status.success());
    assert!(current.join("theme/colors.toml").is_file());
    let actions = fs::read_to_string(trace).unwrap_or_default();
    assert_eq!(actions.lines().filter(|s| *s == "app colours").count(), 1);
    assert_eq!(
        actions.lines().filter(|s| *s == "Windows app mode").count(),
        1
    );
}

#[test]
fn a_competing_save_wins() {
    let temp = Files::new("race");
    let (file, _) = temp.paths();
    fs::write(&file, "newer").unwrap();
    assert_eq!(replace(&file, "before", "ours"), Err(BUSY));
    assert_eq!(fs::read_to_string(file).unwrap(), "newer");
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
}
