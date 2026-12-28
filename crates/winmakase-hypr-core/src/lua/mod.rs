//! Omarchy's config, in the Lua it is written for.
//!
//! prelude.lua builds Hyprland's `hl` table out of the primitives below. A new
//! state is made for every load, as Hyprland does.

use crate::core::{Core, Timer};
use crate::{exec, keys, log, paths, win_keys};
use mlua::{Function, HookTriggers, Lua, MultiValue, Table, Value, VmState};
use serde_json::Value as Json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winmakase_profile::{Span, enabled, now};

/// A config that never ends must not take the desktop with it.
const LOAD_LIMIT: Duration = Duration::from_secs(30);
const CALL_LIMIT: Duration = Duration::from_secs(5);

/// Events Omarchy listens for that are raised here.
const EVENTS: [&str; 22] = [
    "hyprland.start",
    "hyprland.shutdown",
    "config.reloaded",
    "window.open",
    "window.close",
    "window.destroy",
    "window.active",
    "window.title",
    "window.floating",
    "window.fullscreen",
    "window.move_to_workspace",
    "window.update_rules",
    "workspace.created",
    "workspace.removed",
    "workspace.active",
    "workspace.special_active",
    "workspace.move_to_monitor",
    "monitor.added",
    "monitor.removed",
    "monitor.focused",
    "monitor.layout_changed",
    "custom",
];

pub struct Engine {
    lua: Lua,
    internal: Table,
    deadline: Rc<Cell<Instant>>,
}

pub fn to_json(value: &Value) -> Json {
    match value {
        Value::Boolean(on) => (*on).into(),
        Value::Integer(number) => (*number).into(),
        Value::Number(number) => (*number).into(),
        Value::String(text) => text.to_string_lossy().into(),
        Value::Table(table) => {
            let length = table.raw_len();
            let mut map = serde_json::Map::new();
            let mut list = vec![Json::Null; length];
            for (key, value) in table.pairs::<Value, Value>().flatten() {
                match key {
                    Value::Integer(at) if at >= 1 && at as usize <= length => {
                        list[at as usize - 1] = to_json(&value);
                    }
                    key => {
                        map.insert(key.to_string().unwrap_or_default(), to_json(&value));
                    }
                }
            }
            if map.is_empty() && length > 0 {
                return list.into();
            }
            for (at, value) in list.into_iter().enumerate() {
                map.insert((at + 1).to_string(), value);
            }
            map.into()
        }
        _ => Json::Null,
    }
}

pub fn to_lua(lua: &Lua, value: &Json) -> mlua::Result<Value> {
    Ok(match value {
        Json::Null => Value::Nil,
        Json::Bool(on) => Value::Boolean(*on),
        Json::Number(number) => match number.as_i64() {
            Some(whole) => Value::Integer(whole),
            None => Value::Number(number.as_f64().unwrap_or(0.0)),
        },
        Json::String(text) => Value::String(lua.create_string(text)?),
        Json::Array(list) => {
            let table = lua.create_table()?;
            for (at, item) in list.iter().enumerate() {
                table.raw_set(at + 1, to_lua(lua, item)?)?;
            }
            Value::Table(table)
        }
        Json::Object(map) => {
            let table = lua.create_table()?;
            for (name, item) in map {
                table.raw_set(name.as_str(), to_lua(lua, item)?)?;
            }
            Value::Table(table)
        }
    })
}

/// The shell passes Windows device names in Lua strings as they are, and `\D`
/// is no escape Lua knows. Doubles their backslashes where nobody has.
pub fn escape_device_names(source: &str) -> String {
    source.replace(r"\\.\DISPLAY", r"\\\\.\\DISPLAY")
}

impl Engine {
    /// A Lua state with the stand-in's API in it and nothing loaded.
    pub fn new(core: &Rc<RefCell<Core>>) -> mlua::Result<Self> {
        let lua = Lua::new();
        let deadline = Rc::new(Cell::new(Instant::now() + LOAD_LIMIT));
        let limit = deadline.clone();
        lua.set_global_hook(
            HookTriggers::new().every_nth_instruction(200_000),
            move |_, _| {
                if Instant::now() > limit.get() {
                    return Err(mlua::Error::runtime("ran too long, stopped"));
                }
                Ok(VmState::Continue)
            },
        )?;
        let wm = lua.create_table()?;
        primitives(&lua, &wm, core)?;
        let prelude = lua.load(include_str!("prelude.lua")).set_name("=prelude");
        let internal: Table = prelude.call(wm)?;
        Ok(Self {
            lua,
            internal,
            deadline,
        })
    }

    fn call<R: mlua::FromLuaMulti>(
        &self,
        name: &str,
        arguments: impl mlua::IntoLuaMulti,
    ) -> mlua::Result<R> {
        self.deadline.set(Instant::now() + CALL_LIMIT);
        self.internal.get::<Function>(name)?.call(arguments)
    }

    /// Runs a config file. What loaded before an error stays.
    pub fn load(&self, config: &Path) -> Result<(), String> {
        let path = paths::to_posix(&config.to_string_lossy());
        let dir = path.rsplit_once('/').map_or(".", |(dir, _)| dir);
        self.deadline.set(Instant::now() + LOAD_LIMIT);
        let run = || {
            let package: Table = self.lua.globals().get("package")?;
            package.set("path", format!("{dir}/?.lua;{dir}/?/init.lua"))?;
            package.set("cpath", "")?;
            self.lua
                .globals()
                .get::<Function>("dofile")?
                .call::<()>(path.as_str())
        };
        run().map_err(|error: mlua::Error| error.to_string())
    }

    pub fn key(&self, id: i64, down: bool) {
        if let Err(error) = self.call::<()>("key", (id, down)) {
            log::failure("ERROR bind", &error.to_string());
        }
    }

    pub fn timer(&self, id: i64) {
        if let Err(error) = self.call::<()>("timer", id) {
            log::failure("ERROR timer", &error.to_string());
        }
    }

    pub fn fire(&self, event: &str, arguments: &[(&'static str, String)]) {
        let run = || {
            let mut values = vec![Value::String(self.lua.create_string(event)?)];
            for (kind, key) in arguments {
                values.push(Value::String(self.lua.create_string(kind)?));
                values.push(match key.parse() {
                    Ok(address) if *kind == "window" => Value::Integer(address),
                    _ if key.is_empty() => Value::Nil,
                    _ => Value::String(self.lua.create_string(key)?),
                });
            }
            self.call::<()>("fire", MultiValue::from_vec(values))
        };
        if let Err(error) = run() {
            log::failure(&format!("ERROR {event}"), &error.to_string());
        }
    }

    pub fn eval(&self, source: &str) -> String {
        let result = self.call("eval", escape_device_names(source));
        result.unwrap_or_else(|error| format!("error: {error}"))
    }

    /// Gives Windows' own chords to Windows, where no file has bound them.
    pub fn give_chords(&self) {
        if let Err(error) = self.call::<()>("give_chords", ()) {
            log::failure("ERROR Windows' own chords", &error.to_string());
        }
    }

    /// The file of Omarchy's that our own rules wait for, if its config never loaded it.
    pub fn missed(&self) -> Option<String> {
        self.call("missed", ()).unwrap_or_default()
    }

    /// The first and the last workspace of each monitor's own, if the config has that.
    pub fn own_workspaces(&self) -> HashMap<String, (u32, u32)> {
        let own = self.call::<HashMap<String, [u32; 2]>>("own_workspaces", ());
        let own = own.unwrap_or_else(|error| {
            log::failure("ERROR the monitors' own workspaces", &error.to_string());
            HashMap::new()
        });
        let pair = |(name, [first, last]): (String, [u32; 2])| (name, (first, last));
        own.into_iter().map(pair).collect()
    }

    /// None when the text is not a Lua expression.
    pub fn dispatch(&self, source: &str) -> Option<String> {
        match self.call::<Option<String>>("dispatch", escape_device_names(source)) {
            Ok(reply) => reply,
            Err(error) => Some(format!("error: {error}")),
        }
    }

    /// The dispatcher and argument to list for a bind.
    pub fn describe(&self, id: i64, described: bool) -> (String, String) {
        self.call("describe", (id, described)).unwrap_or_default()
    }
}

/// `wm.begin()` and what ends it, for the profile log: a config file with the time it
/// took itself, and a callback with where it is written. The prelude calls them only
/// if they are there.
fn timing(lua: &Lua, wm: &Table) -> mlua::Result<()> {
    // When each began that has not ended, and how much of it others inside it took.
    let open = Rc::new(RefCell::new(Vec::<(i64, i64)>::new()));
    let begin = open.clone();
    let end = move || {
        let mut open = open.borrow_mut();
        let (at, inside) = open.pop().unwrap_or((now(), 0));
        let took = now() - at;
        if let Some((_, inside)) = open.last_mut() {
            *inside += took;
        }
        (at, took - inside)
    };
    let end_of_file = end.clone();
    wm.set(
        "begin",
        lua.create_function(move |_, ()| {
            begin.borrow_mut().push((now(), 0));
            Ok(())
        })?,
    )?;
    let short = |path: &str| path.rsplit('/').next().unwrap_or("").to_owned();
    wm.set(
        "end_file",
        lua.create_function(move |_, path: String| {
            let (at, own) = end_of_file();
            let mut parts = path.rsplitn(3, '/');
            let (name, folder) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            let mut span = Span::new("config")
                .name(&format!("{folder}/{name}"))
                .since(at)
                .always();
            span.set("own", own);
            Ok(())
        })?,
    )?;
    wm.set(
        "end_callback",
        lua.create_function(move |_, (kind, what): (String, Value)| {
            let (at, _) = end();
            let place = match &what {
                Value::Function(function) => {
                    let info = function.info();
                    let file = info.short_src.unwrap_or_default();
                    format!("{}:{}", short(&file), info.line_defined.unwrap_or(0))
                }
                // A dispatcher's name.
                Value::String(name) => name.to_string_lossy(),
                _ => String::new(),
            };
            let kind = kind.replace(' ', ":");
            drop(Span::new("lua").name(&format!("{kind}@{place}")).since(at));
            Ok(())
        })?,
    )?;
    Ok(())
}

fn primitives(lua: &Lua, wm: &Table, core: &Rc<RefCell<Core>>) -> mlua::Result<()> {
    macro_rules! provide {
        ($name:literal, |$lua:pat_param, $core:ident, $arguments:tt: $kind:ty| $body:expr) => {{
            let core = core.clone();
            let function = lua.create_function(move |$lua, $arguments: $kind| {
                #[allow(unused_variables)]
                let $core = &core;
                Ok($body)
            })?;
            wm.set($name, function)?;
        }};
    }

    wm.set("version", crate::ipc::HYPRLAND)?;
    if enabled() {
        timing(lua, wm)?;
    }
    let settings = lua.create_table()?;
    settings.set("alt_tab", core.borrow().alt_tab())?;
    settings.set("console", core.borrow().settings.console.as_deref())?;
    settings.set("agents", core.borrow().settings.agents.as_slice())?;
    let given = lua.create_table()?;
    for (chord, what) in win_keys::given(&core.borrow().settings) {
        let label = chord.label();
        let (mods, key) = label.rsplit_once('+').unwrap_or(("", &label));
        let entry = lua.create_table()?;
        entry.set("mods", mods)?;
        entry.set("key", key)?;
        entry.set("description", win_keys::description(what))?;
        given.push(entry)?;
    }
    settings.set("windows_chords", given)?;
    wm.set("settings", settings)?;
    wm.set("pretend", core.borrow().pretend)?;
    wm.set("windows", include_str!("../windows.lua"))?;
    // Files and processes
    provide!("path", |_, core, path: mlua::LuaString| {
        let native = paths::to_windows(&path.to_string_lossy());
        let kind = std::fs::metadata(&native).ok();
        let kind = kind.map(|meta| if meta.is_dir() { "dir" } else { "file" });
        (native, kind)
    });
    provide!("popen", |lua, core, command: mlua::LuaString| {
        let command = command.to_string_lossy();
        let run = || {
            let started = Instant::now();
            let core = core.borrow();
            let result = core.machine.output(&command, &core.environment);
            let took = started.elapsed().as_millis();
            let name = exec::program_name(&command);
            log::private(
                &format!("popen {took} ms: {name}"),
                &format!("popen {took} ms: {}", command.replace('\n', "; ")),
            );
            result
        };
        match exec::known(&command).map_or_else(run, Ok) {
            Ok((data, code)) => (Some(lua.create_string(&data)?), Value::Integer(code.into())),
            Err(error) => {
                log::failure("WARN popen", &error);
                (None, Value::String(lua.create_string(&error)?))
            }
        }
    });
    provide!("getenv", |_, core, name: String| core
        .borrow()
        .environment
        .get(&name));
    provide!("env", |_, core, (name, value): (String, String)| {
        core.borrow_mut().environment.set(&name, &value);
    });
    provide!("loaded", |_, core, path: String| {
        let path = std::path::PathBuf::from(paths::to_windows(&path));
        let changed = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok();
        core.borrow_mut().loaded.push((path, changed));
    });
    // Saying things
    // What may be in the log, and all of it for a trace.
    provide!("log", |_, core, (text, all): (String, String)| {
        log::private(&text, &all);
    });
    provide!("warn", |_, core, text: String| log::warn(&text));
    provide!("error", |_, core, (label, text): (String, String)| {
        log::failure(&format!("ERROR {label}"), &text);
        core.borrow_mut().errors.push(format!("{label}: {text}"));
    });
    provide!("unknown", |_, core, name: String| {
        core.borrow_mut().record("unknown API", &name);
    });
    provide!("known_event", |_, core, name: String| {
        if !EVENTS.contains(&name.as_str()) {
            core.borrow_mut().record("events never raised", &name);
        }
    });
    provide!("monitor_rule", |_, core, rule: Value| {
        core.borrow_mut().monitor_rule(&to_json(&rule));
    });
    provide!("record", |_, core, (what, arguments): (String, Value)| {
        core.borrow_mut()
            .record(&what, &to_json(&arguments).to_string());
    });
    wm.set(
        "traceback",
        lua.create_function(|lua, error: Value| {
            let text = error.to_string()?;
            lua.traceback(Some(&text), 1)
        })?,
    )?;
    // The desktop
    provide!("window", |lua, core, key: i64| {
        let fields = core.borrow_mut().window_fields(key);
        fields.map(|fields| to_lua(lua, &fields)).transpose()?
    });
    provide!("workspace", |lua, core, key: String| {
        let fields = core.borrow_mut().workspace_fields(&key);
        fields.map(|fields| to_lua(lua, &fields)).transpose()?
    });
    provide!("monitor", |lua, core, key: String| {
        let fields = core.borrow_mut().monitor_fields(&key);
        fields.map(|fields| to_lua(lua, &fields)).transpose()?
    });
    provide!("active", |lua, core, kind: String| {
        let key = core.borrow_mut().active(&kind);
        key.map(|key| to_lua(lua, &key)).transpose()?
    });
    provide!("find", |lua, core, (kind, selector): (String, Value)| {
        let key = core.borrow_mut().find(&kind, &to_json(&selector));
        key.map(|key| to_lua(lua, &key)).transpose()?
    });
    provide!("list", |lua, core, (kind, filter): (String, Value)| {
        let keys = core.borrow_mut().list(&kind, &to_json(&filter));
        to_lua(lua, &Json::Array(keys))?
    });
    provide!("cursor", |_, core, (): ()| core.borrow().machine.cursor());
    provide!("monitor_at", |_, core, (x, y): (f64, f64)| {
        let mut core = core.borrow_mut();
        core.sync();
        let at = core
            .now
            .monitors
            .iter()
            .find(|m| m.rect.contains(x as i32, y as i32));
        at.map(|m| m.key.clone())
    });
    provide!("run", |_, core, (name, arguments): (String, Vec<Value>)| {
        let arguments: Vec<Json> = arguments.iter().map(to_json).collect();
        core.borrow_mut().run(&name, &arguments).err()
    });
    provide!("global", |_, core, (name, down): (String, bool)| {
        core.borrow_mut().global(&name, down);
    });
    // The config
    provide!("config", |_, core, values: Value| {
        core.borrow_mut().set_options(to_json(&values));
    });
    provide!("get_config", |lua, core, name: String| {
        let value = core.borrow().option(&name);
        value.map(|value| to_lua(lua, &value)).transpose()?
    });
    provide!("window_rule", |_, core, rule: Value| {
        core.borrow_mut().add_window_rule(&to_json(&rule))
    });
    provide!("workspace_rule", |_, core, rule: Value| {
        core.borrow_mut().add_workspace_rule(to_json(&rule));
    });
    provide!("enable_rule", |_, core, (id, on): (i64, bool)| {
        let mut core = core.borrow_mut();
        core.refade = true;
        if let Some(rule) = core.rules.iter_mut().find(|rule| rule.id == id) {
            rule.enabled = on;
        }
    });
    provide!("rule_enabled", |_, core, id: i64| {
        core.borrow()
            .rules
            .iter()
            .any(|rule| rule.id == id && rule.enabled)
    });
    provide!("bind", |_,
                      core,
                      (keys, options, both, action): (
        String,
        Value,
        bool,
        String
    )| {
        core.borrow_mut()
            .bind(&keys, to_json(&options), both, action)
    });
    provide!("unbind", |_, core, keys: String| core
        .borrow_mut()
        .unbind(&keys));
    provide!("is_bound", |_, core, keys: String| {
        let chord = keys::parse(&keys);
        let binds = &core.borrow().binds;
        binds.iter().any(|bind| bind.chord.reads_as(&chord))
    });
    provide!("remove_bind", |_, core, id: i64| {
        core.borrow_mut().binds_mut().retain(|bind| bind.id != id);
    });
    provide!("enable_bind", |_, core, (id, on): (i64, bool)| {
        if let Some(bind) = core
            .borrow_mut()
            .binds_mut()
            .iter_mut()
            .find(|bind| bind.id == id)
        {
            bind.enabled = on;
        }
    });
    provide!("bind_info", |lua, core, id: i64| {
        let core = core.borrow();
        let bind = core.binds.iter().find(|bind| bind.id == id);
        let fields = bind.map(|bind| {
            serde_json::json!({
                "enabled": bind.enabled,
                "description": bind.options["description"],
                "key": bind.chord.name,
                "modmask": bind.chord.mods,
            })
        });
        fields.map(|fields| to_lua(lua, &fields)).transpose()?
    });
    provide!("timer", |_, core, (timeout, repeat): (f64, bool)| {
        let mut core = core.borrow_mut();
        let id = core.id();
        let every = Duration::from_millis(timeout.max(1.0) as u64);
        let due = Instant::now() + every;
        core.timers.push(Timer {
            id,
            due,
            every,
            repeat,
            enabled: true,
        });
        id
    });
    provide!("set_timer", |_, core, (id, timeout): (i64, f64)| {
        if let Some(timer) = core
            .borrow_mut()
            .timers
            .iter_mut()
            .find(|timer| timer.id == id)
        {
            timer.every = Duration::from_millis(timeout.max(1.0) as u64);
            timer.due = Instant::now() + timer.every;
        }
    });
    provide!("enable_timer", |_, core, (id, on): (i64, bool)| {
        if let Some(timer) = core
            .borrow_mut()
            .timers
            .iter_mut()
            .find(|timer| timer.id == id)
        {
            if on && !timer.enabled {
                timer.due = Instant::now() + timer.every;
            }
            timer.enabled = on;
        }
    });
    Ok(())
}
