//! `omarchy-hyprland-window-minimize`, which is what Super+M runs. Omarchy's own is a script,
//! and bash needs a fifth of a second before it asks for the first thing.

use serde_json::Value;

use crate::{Outcome, desk, ipc, launch};

/// The mark with the number of the workspace a window was on. Omarchy's dock and `omarchy-dock`
/// look for it.
const FROM: &str = "omarchy-minimized-from-";

fn ask(what: &str) -> Result<Value, String> {
    let answer = ipc::hyprland(what).map_err(|error| error.to_string())?;
    serde_json::from_str(&answer).map_err(|_| answer)
}

/// What the window manager is told, in the script's order. Nothing for a window that waits
/// already, or is on the scratchpad or the console: only a workspace with a number is one to
/// come back to.
fn orders(window: &Value) -> Option<Vec<String>> {
    let address = window["address"].as_str()?;
    let workspace = window["workspace"]["id"].as_u64()?;
    let mark = |sign: &str, tag: &str| {
        format!(
            r#"dispatch hl.dsp.window.tag({{ tag = "{sign}{tag}", window = "address:{address}" }})"#
        )
    };
    let here = format!("{FROM}{workspace}");
    let old = window["tags"].as_array().into_iter().flatten();
    let old = old.filter_map(Value::as_str).filter(|tag| {
        let number = tag.strip_prefix(FROM);
        let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        number.is_some_and(is_number) && **tag != here
    });
    let mut orders: Vec<String> = old.map(|tag| mark("-", tag)).collect();
    orders.push(mark("+", &here));
    orders.push(format!(
        r#"dispatch hl.dsp.window.move({{ workspace = "special:minimized", follow = false, window = "address:{address}" }})"#
    ));
    // The keyboard stays on this workspace, and the pointer where it is.
    orders.push(format!(
        r#"eval local focus = hl.dsp.focus({{ workspace = "{workspace}" }})
if hl.get_config("cursor.no_warps") then return hl.dispatch(focus) end
hl.config({{ cursor = {{ no_warps = true }} }})
local ok, result = pcall(hl.dispatch, focus)
hl.config({{ cursor = {{ no_warps = false }} }})
if not ok then error(result) end
return result"#
    ));
    Some(orders)
}

/// `omarchy-hyprland-window-minimize [window-address]`
pub fn window(args: &[String]) -> Outcome {
    let window = match args.first().filter(|address| !address.is_empty()) {
        Some(address) => {
            let clients = ask("j/clients")?;
            let mut clients = clients.as_array().into_iter().flatten();
            let found = clients.find(|window| window["address"] == **address);
            found.cloned().unwrap_or_default()
        }
        None => ask("j/activewindow")?,
    };
    let Some(orders) = orders(&window) else {
        return Ok(1);
    };
    // Without a dock there is nowhere to bring a window back from.
    if desk::has_no_dock() || launch::dry_run("minimize a window") {
        return Ok(0);
    }
    for order in orders {
        let answer = ipc::hyprland(&order).map_err(|error| error.to_string())?;
        // The script goes on whatever it is told, so a mark that can't be made keeps no window.
        if answer.trim() != "ok" {
            eprintln!("minimize a window: {}", answer.trim());
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_window_manager_is_told_what_omarchys_script_tells_it() {
        let window = json!({
            "address": "0x1c03b4",
            "workspace": { "id": 3, "name": "3" },
            "tags": ["terminal", "omarchy-minimized-from-3", "omarchy-minimized-from-11", "omarchy-minimized-from-x"],
        });
        let orders = orders(&window).unwrap();
        // Read off bin/omarchy-hyprland-window-minimize, with its variables filled in.
        assert_eq!(
            orders[..3],
            [
                r#"dispatch hl.dsp.window.tag({ tag = "-omarchy-minimized-from-11", window = "address:0x1c03b4" })"#,
                r#"dispatch hl.dsp.window.tag({ tag = "+omarchy-minimized-from-3", window = "address:0x1c03b4" })"#,
                r#"dispatch hl.dsp.window.move({ workspace = "special:minimized", follow = false, window = "address:0x1c03b4" })"#,
            ]
        );
        assert!(orders[3].contains(r#"hl.dsp.focus({ workspace = "3" })"#));
        assert_eq!(orders.len(), 4);
    }

    #[test]
    fn a_window_without_a_numbered_workspace_stays_where_it_is() {
        assert_eq!(orders(&json!({})), None);
        let console = json!({ "address": "0x1", "workspace": { "id": -98, "name": "special:qconsole" }, "tags": [] });
        assert_eq!(orders(&console), None);
    }
}
