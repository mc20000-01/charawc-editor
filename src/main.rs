// charaWC Config Editor — native Rust/egui app that reads and writes
// ~/.config/charawc/config.lua directly.

use eframe::egui;
use mlua::{Lua, Table, Value};
use regex::Regex;
use std::fs;
use std::path::PathBuf;

// ---------------------------------------------------------------------
// Color helpers (stored as [u8;3], edited with egui's color picker)
// ---------------------------------------------------------------------
fn hex_to_rgb(s: &str) -> [u8; 3] {
    let s = s.trim().trim_start_matches('#');
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(0);
        [r, g, b]
    } else {
        [0, 0, 0]
    }
}
fn rgb_to_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

// ---------------------------------------------------------------------
// Bindings
// ---------------------------------------------------------------------
#[derive(Clone, PartialEq)]
enum AppTarget {
    Terminal,
    Filebrowser,
}

#[derive(Clone)]
enum BindKind {
    App(AppTarget),
    Spawn(String), // comma separated argv, editable
    Action(String),
}

#[derive(Clone)]
struct BindingRow {
    key: String,
    kind: BindKind,
}

const ACTIONS: [&str; 6] = ["close", "reload", "fullscreen", "maximize", "minimize", "quit"];
const MODULES: [&str; 7] = [
    "workspaces",
    "taskbar",
    "clock",
    "volume",
    "cpu",
    "memory",
    "network",
];

// ---------------------------------------------------------------------
// App state — mirrors every setting in CONFIG.md
// ---------------------------------------------------------------------
struct State {
    config_path: String,
    status: String,

    mod_key: String,
    raise_maximized: bool,
    layout_mode: String,
    layout_axis: String,
    layout_max: i64,
    workspace_count: i64,

    wall_path: String,
    wall_mode: String,
    wall_bg: [u8; 3],

    tb_enabled: bool,
    tb_height: i64,
    tb_buttons_style: String,
    tb_buttons_position: String,
    tb_title_position: String,
    tb_fullscreen_action: String,
    tb_buttons: Vec<String>,
    circle_preset: String, // "macos" or "custom"
    circle_close: [u8; 3],
    circle_min: [u8; 3],
    circle_fs: [u8; 3],

    max_borders: bool,
    max_titlebar: bool,
    ui_font: String,
    cursor_theme: String,
    cursor_size: i64,

    bar_enabled: bool,
    bar_position: String,
    bar_layer: String,
    bar_height: i64,
    bar_exclusive: bool,
    bar_bg: [u8; 3],
    bar_fg: [u8; 3],
    bar_accent: [u8; 3],
    bar_muted: [u8; 3],
    bar_font: String,
    bar_padding: i64,
    bar_spacing: i64,

    modules_left: Vec<String>,
    modules_center: Vec<String>,
    modules_right: Vec<String>,

    ws_format: String,
    ws_mod_count: i64,
    win_empty: String,
    win_max_length: i64,

    taskbar_max_length: i64,
    taskbar_scope: String,
    taskbar_overflow: String,
    taskbar_min_width: i64,
    taskbar_max_width: i64,
    taskbar_scroll_step: i64,

    vol_format: String,
    vol_format_muted: String,
    vol_interval: i64,
    clock_format: String,
    clock_interval: i64,
    cpu_format: String,
    cpu_interval: i64,
    mem_format: String,
    mem_interval: i64,
    net_format_online: String,
    net_format_offline: String,
    net_interval: i64,

    terminal_argv: String,
    filebrowser_argv: String,
    bindings: Vec<BindingRow>,
    exec_once: String, // newline separated in the UI
    exec_always: String,
}

impl Default for State {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_default();
        Self {
            config_path: home
                .join(".config/charawc/config.lua")
                .to_string_lossy()
                .to_string(),
            status: String::new(),

            mod_key: "logo".into(),
            raise_maximized: false,
            layout_mode: "floating".into(),
            layout_axis: "vertical".into(),
            layout_max: 4,
            workspace_count: 9,

            wall_path: String::new(),
            wall_mode: "fill".into(),
            wall_bg: hex_to_rgb("#282828"),

            tb_enabled: true,
            tb_height: 28,
            tb_buttons_style: "circles".into(),
            tb_buttons_position: "left".into(),
            tb_title_position: "center".into(),
            tb_fullscreen_action: "maximize".into(),
            tb_buttons: vec!["close".into(), "minimize".into(), "fullscreen".into()],
            circle_preset: "macos".into(),
            circle_close: hex_to_rgb("#ff5f57"),
            circle_min: hex_to_rgb("#ffbd2e"),
            circle_fs: hex_to_rgb("#28c840"),

            max_borders: true,
            max_titlebar: true,
            ui_font: "MonaspiceRn Nerd Font:style=Regular:size=10".into(),
            cursor_theme: "BreezeX-RosePine-Linux".into(),
            cursor_size: 24,

            bar_enabled: true,
            bar_position: "top".into(),
            bar_layer: "top".into(),
            bar_height: 30,
            bar_exclusive: true,
            bar_bg: hex_to_rgb("#282828"),
            bar_fg: hex_to_rgb("#ebdbb2"),
            bar_accent: hex_to_rgb("#d3869b"),
            bar_muted: hex_to_rgb("#a89984"),
            bar_font: "MonaspiceRn Nerd Font Regular 10".into(),
            bar_padding: 10,
            bar_spacing: 14,

            modules_left: vec!["workspaces".into()],
            modules_center: vec!["taskbar".into()],
            modules_right: vec!["memory".into(), "volume".into(), "clock".into()],

            ws_format: "%n".into(),
            ws_mod_count: 9,
            win_empty: "Desktop".into(),
            win_max_length: 64,

            taskbar_max_length: 20,
            taskbar_scope: "monitor".into(),
            taskbar_overflow: "shrink".into(),
            taskbar_min_width: 56,
            taskbar_max_width: 500,
            taskbar_scroll_step: 80,

            vol_format: "\u{f057e} %p%".into(),
            vol_format_muted: "Muted".into(),
            vol_interval: 3600,
            clock_format: "%a %d/%m/%Y  %H:%M".into(),
            clock_interval: 30,
            cpu_format: "CPU %p%".into(),
            cpu_interval: 2,
            mem_format: "RAM %p%".into(),
            mem_interval: 2,
            net_format_online: "%i".into(),
            net_format_offline: "Offline".into(),
            net_interval: 2,

            terminal_argv: "kitty".into(),
            filebrowser_argv: "dolphin".into(),
            bindings: vec![
                BindingRow { key: "mod+q".into(), kind: BindKind::App(AppTarget::Terminal) },
                BindingRow { key: "mod+e".into(), kind: BindKind::App(AppTarget::Filebrowser) },
                BindingRow { key: "mod+c".into(), kind: BindKind::Action("close".into()) },
                BindingRow { key: "mod+x".into(), kind: BindKind::Action("reload".into()) },
                BindingRow { key: "mod+r".into(), kind: BindKind::Spawn("rofi, -show, drun".into()) },
                BindingRow { key: "mod+s".into(), kind: BindKind::Spawn("hyprshot, -zm, region, -o, ~/Pictures".into()) },
                BindingRow { key: "mod+d".into(), kind: BindKind::Spawn("obs".into()) },
            ],
            exec_once: String::new(),
            exec_always: String::new(),
        }
    }
}

// ---------------------------------------------------------------------
// Loading an existing config.lua via a real Lua evaluation
// ---------------------------------------------------------------------
fn get_str(t: &Table, key: &str, default: &str) -> String {
    t.get::<_, String>(key).unwrap_or_else(|_| default.to_string())
}
fn get_bool(t: &Table, key: &str, default: bool) -> bool {
    t.get::<_, bool>(key).unwrap_or(default)
}
fn get_int(t: &Table, key: &str, default: i64) -> i64 {
    t.get::<_, i64>(key).unwrap_or(default)
}
fn get_table<'l>(t: &Table<'l>, key: &str) -> Option<Table<'l>> {
    t.get::<_, Table>(key).ok()
}
fn get_str_list(t: &Table, key: &str) -> Option<Vec<String>> {
    let inner: Table = t.get(key).ok()?;
    let mut out = vec![];
    for pair in inner.sequence_values::<String>() {
        if let Ok(s) = pair {
            out.push(s);
        }
    }
    Some(out)
}

fn load_config(path: &str) -> Result<State, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Couldn't read file: {e}"))?;
    let mut s = State::default();
    s.config_path = path.to_string();

    // terminal / filebrowser are plain Lua locals, not part of the
    // returned table, so pull them out with a small regex pass first.
    let re = Regex::new(r#"local\s+(terminal|filebrowser)\s*=\s*\{([^}]*)\}"#).unwrap();
    for cap in re.captures_iter(&text) {
        let items: Vec<String> = cap[2]
            .split(',')
            .map(|p| p.trim().trim_matches('"').to_string())
            .filter(|p| !p.is_empty())
            .collect();
        let csv = items.join(", ");
        if &cap[1] == "terminal" {
            s.terminal_argv = csv;
        } else {
            s.filebrowser_argv = csv;
        }
    }

    let lua = Lua::new();
    let config: Table = lua
        .load(&text)
        .set_name(path)
        .eval()
        .map_err(|e| format!("Lua error while loading config: {e}"))?;

    s.mod_key = get_str(&config, "mod", &s.mod_key);
    s.raise_maximized = get_bool(&config, "raise_maximized_on_click", s.raise_maximized);

    if let Some(layout) = get_table(&config, "layout") {
        s.layout_mode = get_str(&layout, "mode", &s.layout_mode);
        s.layout_axis = get_str(&layout, "axis", &s.layout_axis);
        s.layout_max = get_int(&layout, "max", s.layout_max);
    }

    if let Some(app) = get_table(&config, "appearance") {
        if let Some(wall) = get_table(&app, "wallpaper") {
            s.wall_path = get_str(&wall, "path", "");
            s.wall_mode = get_str(&wall, "mode", &s.wall_mode);
            s.wall_bg = hex_to_rgb(&get_str(&wall, "background", "#282828"));
        }
        if let Some(tb) = get_table(&app, "titlebar") {
            s.tb_enabled = get_bool(&tb, "enabled", s.tb_enabled);
            s.tb_height = get_int(&tb, "height", s.tb_height);
            s.tb_buttons_style = get_str(&tb, "buttons_style", &s.tb_buttons_style);
            s.tb_buttons_position = get_str(&tb, "buttons_position", &s.tb_buttons_position);
            s.tb_title_position = get_str(&tb, "title_position", &s.tb_title_position);
            s.tb_fullscreen_action = get_str(&tb, "fullscreen_action", &s.tb_fullscreen_action);
            if let Some(btns) = get_str_list(&tb, "buttons") {
                s.tb_buttons = btns;
            }
            if let Some(cc) = get_table(&tb, "circle_colors") {
                s.circle_preset = get_str(&cc, "preset", &s.circle_preset);
                if let Ok(v) = cc.get::<_, String>("close") {
                    s.circle_close = hex_to_rgb(&v);
                }
                if let Ok(v) = cc.get::<_, String>("minimize") {
                    s.circle_min = hex_to_rgb(&v);
                }
                if let Ok(v) = cc.get::<_, String>("fullscreen") {
                    s.circle_fs = hex_to_rgb(&v);
                }
            }
        }
        if let Some(mx) = get_table(&app, "maximize") {
            s.max_borders = get_bool(&mx, "borders", s.max_borders);
            s.max_titlebar = get_bool(&mx, "titlebar", s.max_titlebar);
        }
        s.ui_font = get_str(&app, "font", &s.ui_font);
        if let Some(cur) = get_table(&app, "cursor") {
            s.cursor_theme = get_str(&cur, "theme", &s.cursor_theme);
            s.cursor_size = get_int(&cur, "size", s.cursor_size);
        }
    }

    if let Some(bar) = get_table(&config, "bar") {
        s.bar_enabled = get_bool(&bar, "enabled", s.bar_enabled);
        s.bar_position = get_str(&bar, "position", &s.bar_position);
        s.bar_layer = get_str(&bar, "layer", &s.bar_layer);
        s.bar_height = get_int(&bar, "height", s.bar_height);
        s.bar_exclusive = get_bool(&bar, "exclusive", s.bar_exclusive);
        s.bar_bg = hex_to_rgb(&get_str(&bar, "background", "#282828"));
        s.bar_fg = hex_to_rgb(&get_str(&bar, "foreground", "#ebdbb2"));
        s.bar_accent = hex_to_rgb(&get_str(&bar, "accent", "#d3869b"));
        s.bar_muted = hex_to_rgb(&get_str(&bar, "muted", "#a89984"));
        s.bar_font = get_str(&bar, "font", &s.bar_font);
        s.bar_padding = get_int(&bar, "padding", s.bar_padding);
        s.bar_spacing = get_int(&bar, "spacing", s.bar_spacing);

        if let Some(modules) = get_table(&bar, "modules") {
            if let Some(v) = get_str_list(&modules, "left") {
                s.modules_left = v;
            }
            if let Some(v) = get_str_list(&modules, "center") {
                s.modules_center = v;
            }
            if let Some(v) = get_str_list(&modules, "right") {
                s.modules_right = v;
            }
        }
        if let Some(w) = get_table(&bar, "workspaces") {
            s.ws_mod_count = get_int(&w, "count", s.ws_mod_count);
            s.ws_format = get_str(&w, "format", &s.ws_format);
        }
        if let Some(w) = get_table(&bar, "window") {
            s.win_empty = get_str(&w, "empty", &s.win_empty);
            s.win_max_length = get_int(&w, "max_length", s.win_max_length);
        }
        if let Some(t) = get_table(&bar, "taskbar") {
            s.taskbar_max_length = get_int(&t, "max_length", s.taskbar_max_length);
            s.taskbar_scope = get_str(&t, "scope", &s.taskbar_scope);
            s.taskbar_overflow = get_str(&t, "overflow", &s.taskbar_overflow);
            s.taskbar_min_width = get_int(&t, "min_width", s.taskbar_min_width);
            s.taskbar_max_width = get_int(&t, "max_width", s.taskbar_max_width);
            s.taskbar_scroll_step = get_int(&t, "scroll_step", s.taskbar_scroll_step);
        }
        if let Some(v) = get_table(&bar, "volume") {
            s.vol_format = get_str(&v, "format", &s.vol_format);
            s.vol_format_muted = get_str(&v, "format_muted", &s.vol_format_muted);
            s.vol_interval = get_int(&v, "interval", s.vol_interval);
        }
        if let Some(v) = get_table(&bar, "clock") {
            s.clock_format = get_str(&v, "format", &s.clock_format);
            s.clock_interval = get_int(&v, "interval", s.clock_interval);
        }
        if let Some(v) = get_table(&bar, "cpu") {
            s.cpu_format = get_str(&v, "format", &s.cpu_format);
            s.cpu_interval = get_int(&v, "interval", s.cpu_interval);
        }
        if let Some(v) = get_table(&bar, "memory") {
            s.mem_format = get_str(&v, "format", &s.mem_format);
            s.mem_interval = get_int(&v, "interval", s.mem_interval);
        }
        if let Some(v) = get_table(&bar, "network") {
            s.net_format_online = get_str(&v, "format_online", &s.net_format_online);
            s.net_format_offline = get_str(&v, "format_offline", &s.net_format_offline);
            s.net_interval = get_int(&v, "interval", s.net_interval);
        }
    }

    // Bindings: keep only the hand-authored ones (drop the generated
    // ctrl+1..N / ctrl+shift+1..N workspace switchers so re-saving
    // doesn't duplicate them — those are regenerated from workspace_count).
    if let Ok(bindings_tbl) = config.get::<_, Table>("bindings") {
        let mut rows = vec![];
        for entry in bindings_tbl.sequence_values::<Table>() {
            let Ok(b) = entry else { continue };
            let key: String = b.get("key").unwrap_or_default();
            if key.starts_with("ctrl+") {
                continue; // generated workspace bindings, skip
            }
            let kind = if let Ok(action) = b.get::<_, String>("action") {
                BindKind::Action(action)
            } else {
                match b.get::<_, Value>("spawn") {
                    Ok(Value::Table(t)) => {
                        let items: Vec<String> = t
                            .sequence_values::<String>()
                            .filter_map(|r| r.ok())
                            .collect();
                        let csv = items.join(", ");
                        if csv == s.terminal_argv {
                            BindKind::App(AppTarget::Terminal)
                        } else if csv == s.filebrowser_argv {
                            BindKind::App(AppTarget::Filebrowser)
                        } else {
                            BindKind::Spawn(csv)
                        }
                    }
                    _ => BindKind::Spawn(String::new()),
                }
            };
            rows.push(BindingRow { key, kind });
        }
        if !rows.is_empty() {
            s.bindings = rows;
        }
    }

    if let Some(v) = get_str_list(&config, "exec_once") {
        s.exec_once = v.join("\n");
    }
    if let Some(v) = get_str_list(&config, "exec") {
        s.exec_always = v.join("\n");
    }

    Ok(s)
}

// ---------------------------------------------------------------------
// Generating config.lua text from the current state
// ---------------------------------------------------------------------
fn lstr(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
fn argv_table(csv: &str) -> String {
    let parts: Vec<String> = csv
        .split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(lstr)
        .collect();
    format!("{{ {} }}", parts.join(", "))
}
fn str_list(items: &[String]) -> String {
    format!("{{ {} }}", items.iter().map(|s| lstr(s)).collect::<Vec<_>>().join(", "))
}
fn ind(n: usize) -> String {
    "    ".repeat(n)
}

fn generate_lua(s: &State) -> String {
    let mut o = String::new();
    o += "-- charaWC configuration. See ~/temp/charawc/CONFIG.md for every setting.\n\n";
    o += &format!("local terminal = {}\n", argv_table(&s.terminal_argv));
    o += &format!("local filebrowser = {}\n", argv_table(&s.filebrowser_argv));
    o += "local home = assert(os.getenv(\"HOME\"), \"HOME is not set\")\n\n";

    o += "local config = {\n";
    o += &format!("{}mod = {},\n", ind(1), lstr(&s.mod_key));
    o += &format!("{}raise_maximized_on_click = {},\n\n", ind(1), s.raise_maximized);

    o += &format!("{}layout = {{\n", ind(1));
    o += &format!("{}mode = {},\n", ind(2), lstr(&s.layout_mode));
    o += &format!("{}axis = {},\n", ind(2), lstr(&s.layout_axis));
    o += &format!("{}max = {},\n", ind(2), s.layout_max);
    o += &format!("{}}},\n\n", ind(1));

    o += &format!("{}appearance = {{\n", ind(1));
    o += &format!("{}wallpaper = {{\n", ind(2));
    if !s.wall_path.trim().is_empty() {
        o += &format!("{}path = {},\n", ind(3), lstr(&s.wall_path));
    } else {
        o += &format!("{}-- path = \"~/wall/paper.png\",\n", ind(3));
    }
    o += &format!("{}mode = {},\n", ind(3), lstr(&s.wall_mode));
    o += &format!("{}background = {},\n", ind(3), lstr(&rgb_to_hex(s.wall_bg)));
    o += &format!("{}}},\n", ind(2));

    o += &format!("{}titlebar = {{\n", ind(2));
    o += &format!("{}enabled = {},\n", ind(3), s.tb_enabled);
    o += &format!("{}height = {},\n", ind(3), s.tb_height);
    o += &format!("{}buttons_style = {},\n", ind(3), lstr(&s.tb_buttons_style));
    o += &format!("{}buttons_position = {},\n", ind(3), lstr(&s.tb_buttons_position));
    o += &format!("{}title_position = {},\n", ind(3), lstr(&s.tb_title_position));
    o += &format!("{}fullscreen_action = {},\n", ind(3), lstr(&s.tb_fullscreen_action));
    o += &format!("{}buttons = {},\n", ind(3), str_list(&s.tb_buttons));
    o += &format!("{}circle_colors = {{\n", ind(3));
    o += &format!("{}preset = {},\n", ind(4), lstr(&s.circle_preset));
    if s.circle_preset == "custom" {
        o += &format!(
            "{}close = {}, minimize = {}, fullscreen = {},\n",
            ind(4),
            lstr(&rgb_to_hex(s.circle_close)),
            lstr(&rgb_to_hex(s.circle_min)),
            lstr(&rgb_to_hex(s.circle_fs))
        );
    } else {
        o += &format!("{}-- custom colors:\n", ind(4));
        o += &format!(
            "{}-- close = \"#ff5f57\", minimize = \"#ffbd2e\", fullscreen = \"#28c840\",\n",
            ind(4)
        );
    }
    o += &format!("{}}},\n", ind(3));
    o += &format!("{}}},\n\n", ind(2));

    o += &format!(
        "{}maximize = {{ borders = {}, titlebar = {} }},\n\n",
        ind(2),
        s.max_borders,
        s.max_titlebar
    );
    o += &format!("{}font = {},\n", ind(2), lstr(&s.ui_font));
    o += &format!(
        "{}cursor = {{ theme = {}, size = {} }},\n",
        ind(2),
        lstr(&s.cursor_theme),
        s.cursor_size
    );
    o += &format!("{}}},\n\n", ind(1));

    o += &format!("{}bar = {{\n", ind(1));
    o += &format!("{}enabled = {},\n", ind(2), s.bar_enabled);
    o += &format!("{}position = {},\n", ind(2), lstr(&s.bar_position));
    o += &format!("{}layer = {},\n", ind(2), lstr(&s.bar_layer));
    o += &format!("{}height = {},\n", ind(2), s.bar_height);
    o += &format!("{}exclusive = {},\n", ind(2), s.bar_exclusive);
    o += &format!("{}background = {},\n", ind(2), lstr(&rgb_to_hex(s.bar_bg)));
    o += &format!("{}foreground = {},\n", ind(2), lstr(&rgb_to_hex(s.bar_fg)));
    o += &format!("{}accent = {},\n", ind(2), lstr(&rgb_to_hex(s.bar_accent)));
    o += &format!("{}muted = {},\n", ind(2), lstr(&rgb_to_hex(s.bar_muted)));
    o += &format!("{}font = {},\n", ind(2), lstr(&s.bar_font));
    o += &format!("{}padding = {},\n", ind(2), s.bar_padding);
    o += &format!("{}spacing = {},\n", ind(2), s.bar_spacing);
    o += &format!("{}modules = {{\n", ind(2));
    o += &format!("{}left = {},\n", ind(3), str_list(&s.modules_left));
    o += &format!("{}center = {},\n", ind(3), str_list(&s.modules_center));
    o += &format!("{}right = {},\n", ind(3), str_list(&s.modules_right));
    o += &format!("{}}},\n", ind(2));
    o += &format!(
        "{}workspaces = {{ count = {}, format = {} }},\n",
        ind(2),
        s.ws_mod_count,
        lstr(&s.ws_format)
    );
    o += &format!(
        "{}window = {{ empty = {}, max_length = {} }},\n",
        ind(2),
        lstr(&s.win_empty),
        s.win_max_length
    );
    o += &format!("{}taskbar = {{\n", ind(2));
    o += &format!("{}max_length = {},\n", ind(3), s.taskbar_max_length);
    o += &format!("{}scope = {},\n", ind(3), lstr(&s.taskbar_scope));
    o += &format!("{}overflow = {},\n", ind(3), lstr(&s.taskbar_overflow));
    o += &format!("{}min_width = {},\n", ind(3), s.taskbar_min_width);
    o += &format!("{}max_width = {},\n", ind(3), s.taskbar_max_width);
    o += &format!("{}scroll_step = {},\n", ind(3), s.taskbar_scroll_step);
    o += &format!("{}}},\n", ind(2));
    o += &format!(
        "{}volume = {{ format = {}, format_muted = {}, interval = {} }},\n",
        ind(2),
        lstr(&s.vol_format),
        lstr(&s.vol_format_muted),
        s.vol_interval
    );
    o += &format!(
        "{}clock = {{ format = {}, interval = {} }},\n",
        ind(2),
        lstr(&s.clock_format),
        s.clock_interval
    );
    o += &format!(
        "{}cpu = {{ format = {}, interval = {} }},\n",
        ind(2),
        lstr(&s.cpu_format),
        s.cpu_interval
    );
    o += &format!(
        "{}memory = {{ format = {}, interval = {} }},\n",
        ind(2),
        lstr(&s.mem_format),
        s.mem_interval
    );
    o += &format!("{}network = {{\n", ind(2));
    o += &format!("{}format_online = {},\n", ind(3), lstr(&s.net_format_online));
    o += &format!("{}format_offline = {},\n", ind(3), lstr(&s.net_format_offline));
    o += &format!("{}interval = {},\n", ind(3), s.net_interval);
    o += &format!("{}}},\n", ind(2));
    o += &format!("{}}},\n\n", ind(1));

    o += &format!("{}bindings = {{\n", ind(1));
    for b in &s.bindings {
        match &b.kind {
            BindKind::App(AppTarget::Terminal) => {
                o += &format!("{}{{ key = {}, spawn = terminal }},\n", ind(2), lstr(&b.key));
            }
            BindKind::App(AppTarget::Filebrowser) => {
                o += &format!("{}{{ key = {}, spawn = filebrowser }},\n", ind(2), lstr(&b.key));
            }
            BindKind::Spawn(csv) => {
                o += &format!(
                    "{}{{ key = {}, spawn = {} }},\n",
                    ind(2),
                    lstr(&b.key),
                    argv_table(csv)
                );
            }
            BindKind::Action(a) => {
                o += &format!("{}{{ key = {}, action = {} }},\n", ind(2), lstr(&b.key), lstr(a));
            }
        }
    }
    o += &format!("{}}},\n", ind(1));

    let once: Vec<String> = s.exec_once.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let always: Vec<String> = s.exec_always.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    o += &format!("{}exec_once = {},\n", ind(1), str_list(&once));
    o += &format!("{}exec = {},\n", ind(1), str_list(&always));
    o += "}\n\n";

    o += &format!(
        "-- Ctrl+1..{n} switches workspace; Ctrl+Shift+1..{n} moves the focused window.\n",
        n = s.workspace_count
    );
    o += &format!("for workspace = 1, {} do\n", s.workspace_count);
    o += &format!("{}table.insert(config.bindings, {{\n", ind(1));
    o += &format!("{}key = \"ctrl+\" .. workspace,\n", ind(2));
    o += &format!("{}action = \"workspace\",\n", ind(2));
    o += &format!("{}args = {{ workspace }},\n", ind(2));
    o += &format!("{}}})\n", ind(1));
    o += &format!("{}table.insert(config.bindings, {{\n", ind(1));
    o += &format!("{}key = \"ctrl+shift+\" .. workspace,\n", ind(2));
    o += &format!("{}action = \"move_workspace\",\n", ind(2));
    o += &format!("{}args = {{ workspace }},\n", ind(2));
    o += &format!("{}}})\n", ind(1));
    o += "end\n\n";

    o += "-- Super+left drag moves a window; Super+right drag resizes it.\n\n";
    o += "return config\n";
    o
}

// ---------------------------------------------------------------------
// App / UI
// ---------------------------------------------------------------------
#[derive(PartialEq, Clone, Copy)]
enum Tab {
    General,
    Appearance,
    Bar,
    Bindings,
    Autostart,
}

struct App {
    state: State,
    tab: Tab,
    preview: String,
}

impl App {
    fn new() -> Self {
        let default_path = State::default().config_path;
        let state = match load_config(&default_path) {
            Ok(mut s) => {
                s.status = format!("Loaded {}", default_path);
                s
            }
            Err(e) => {
                let mut s = State::default();
                s.status = format!("Using defaults ({e})");
                s
            }
        };
        let preview = generate_lua(&state);
        Self { state, tab: Tab::General, preview }
    }

    fn regen(&mut self) {
        self.preview = generate_lua(&self.state);
    }

    fn reload(&mut self) {
        match load_config(&self.state.config_path) {
            Ok(mut s) => {
                s.status = format!("Reloaded {}", self.state.config_path);
                self.state = s;
                self.regen();
            }
            Err(e) => self.state.status = format!("Reload failed: {e}"),
        }
    }

    fn save(&mut self) {
        self.regen();
        let path = PathBuf::from(&self.state.config_path);
        if let Some(parent) = path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                self.state.status = format!("Couldn't create {}: {e}", parent.display());
                return;
            }
        }
        match fs::write(&path, &self.preview) {
            Ok(_) => self.state.status = format!("Saved {}", path.display()),
            Err(e) => self.state.status = format!("Save failed: {e}"),
        }
    }
}

fn color_row(ui: &mut egui::Ui, label: &str, c: &mut [u8; 3]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        if ui.color_edit_button_srgb(c).changed() {
            changed = true;
        }
        ui.monospace(rgb_to_hex(*c));
    });
    changed
}

fn combo(ui: &mut egui::Ui, id: &str, label: &str, current: &mut String, options: &[&str]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_source(id)
            .selected_text(current.clone())
            .show_ui(ui, |ui| {
                for opt in options {
                    if ui.selectable_value(current, opt.to_string(), *opt).changed() {
                        changed = true;
                    }
                }
            });
    });
    changed
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        if ui.text_edit_singleline(value).changed() {
            changed = true;
        }
    });
    changed
}

fn int_field(ui: &mut egui::Ui, label: &str, value: &mut i64) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        if ui.add(egui::DragValue::new(value)).changed() {
            changed = true;
        }
    });
    changed
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut dirty = false;

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("charaWC config editor");
                ui.separator();
                ui.label("Path:");
                ui.text_edit_singleline(&mut self.state.config_path);
                if ui.button("Reload from disk").clicked() {
                    self.reload();
                }
                if ui.button("Save").clicked() {
                    self.save();
                }
            });
            ui.horizontal(|ui| {
                for (t, name) in [
                    (Tab::General, "General"),
                    (Tab::Appearance, "Appearance"),
                    (Tab::Bar, "Bar"),
                    (Tab::Bindings, "Keybindings"),
                    (Tab::Autostart, "Autostart"),
                ] {
                    if ui.selectable_label(self.tab == t, name).clicked() {
                        self.tab = t;
                    }
                }
            });
            ui.label(egui::RichText::new(&self.state.status).weak());
            ui.add_space(4.0);
        });

        egui::SidePanel::right("preview")
            .resizable(true)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.heading("Live preview");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.preview.clone())
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let s = &mut self.state;
                match self.tab {
                    Tab::General => {
                        ui.heading("General");
                        dirty |= combo(ui, "mod", "Mod key", &mut s.mod_key, &["logo", "alt", "ctrl+alt"]);
                        dirty |= ui.checkbox(&mut s.raise_maximized, "Keep floating windows above a clicked maximized window").changed();
                        ui.separator();
                        ui.label("Layout");
                        dirty |= combo(ui, "lmode", "Mode", &mut s.layout_mode, &["floating", "split", "quad"]);
                        dirty |= combo(ui, "laxis", "Axis", &mut s.layout_axis, &["vertical", "horizontal"]);
                        dirty |= int_field(ui, "Max tiled windows", &mut s.layout_max);
                        ui.separator();
                        ui.label("Workspaces");
                        dirty |= int_field(ui, "Workspace count", &mut s.workspace_count);
                    }
                    Tab::Appearance => {
                        ui.heading("Wallpaper");
                        dirty |= field(ui, "Path (blank = commented out)", &mut s.wall_path);
                        dirty |= combo(ui, "wmode", "Mode", &mut s.wall_mode, &["fill", "fit", "stretch", "center", "tile"]);
                        dirty |= color_row(ui, "Background", &mut s.wall_bg);

                        ui.separator();
                        ui.heading("Titlebar");
                        dirty |= ui.checkbox(&mut s.tb_enabled, "Enabled").changed();
                        dirty |= int_field(ui, "Height", &mut s.tb_height);
                        dirty |= combo(ui, "tbstyle", "Buttons style", &mut s.tb_buttons_style, &["circles", "classic"]);
                        dirty |= combo(ui, "tbpos", "Buttons position", &mut s.tb_buttons_position, &["left", "right"]);
                        dirty |= combo(ui, "tbtitlepos", "Title position", &mut s.tb_title_position, &["left", "center", "right"]);
                        dirty |= combo(ui, "tbfs", "Fullscreen action", &mut s.tb_fullscreen_action, &["maximize", "fullscreen"]);
                        ui.label("Buttons shown (order matters)");
                        ui.horizontal(|ui| {
                            for name in ["close", "minimize", "fullscreen"] {
                                let mut on = s.tb_buttons.iter().any(|b| b == name);
                                if ui.checkbox(&mut on, name).changed() {
                                    if on {
                                        s.tb_buttons.push(name.into());
                                    } else {
                                        s.tb_buttons.retain(|b| b != name);
                                    }
                                    dirty = true;
                                }
                            }
                        });
                        dirty |= combo(ui, "circlepreset", "Circle color preset", &mut s.circle_preset, &["macos", "custom"]);
                        if s.circle_preset == "custom" {
                            dirty |= color_row(ui, "Close", &mut s.circle_close);
                            dirty |= color_row(ui, "Minimize", &mut s.circle_min);
                            dirty |= color_row(ui, "Fullscreen", &mut s.circle_fs);
                        }

                        ui.separator();
                        ui.heading("Maximize");
                        dirty |= ui.checkbox(&mut s.max_borders, "Keep border when maximized").changed();
                        dirty |= ui.checkbox(&mut s.max_titlebar, "Keep titlebar when maximized").changed();

                        ui.separator();
                        ui.heading("Font and cursor");
                        dirty |= field(ui, "Titlebar font", &mut s.ui_font);
                        dirty |= field(ui, "Cursor theme", &mut s.cursor_theme);
                        dirty |= int_field(ui, "Cursor size", &mut s.cursor_size);
                    }
                    Tab::Bar => {
                        ui.heading("charabar");
                        dirty |= ui.checkbox(&mut s.bar_enabled, "Enabled").changed();
                        dirty |= combo(ui, "barpos", "Position", &mut s.bar_position, &["top", "bottom"]);
                        dirty |= combo(ui, "barlayer", "Layer", &mut s.bar_layer, &["top", "bottom"]);
                        dirty |= int_field(ui, "Height", &mut s.bar_height);
                        dirty |= ui.checkbox(&mut s.bar_exclusive, "Exclusive zone").changed();

                        ui.separator();
                        dirty |= color_row(ui, "Background", &mut s.bar_bg);
                        dirty |= color_row(ui, "Foreground", &mut s.bar_fg);
                        dirty |= color_row(ui, "Accent", &mut s.bar_accent);
                        dirty |= color_row(ui, "Muted", &mut s.bar_muted);
                        dirty |= field(ui, "Font", &mut s.bar_font);
                        dirty |= int_field(ui, "Padding", &mut s.bar_padding);
                        dirty |= int_field(ui, "Spacing", &mut s.bar_spacing);

                        ui.separator();
                        ui.heading("Modules");
                        ui.horizontal(|ui| {
                            for (label, col) in [
                                ("Left", &mut s.modules_left),
                                ("Center", &mut s.modules_center),
                                ("Right", &mut s.modules_right),
                            ] {
                                ui.vertical(|ui| {
                                    ui.label(label);
                                    for m in MODULES {
                                        let mut on = col.iter().any(|c| c == m);
                                        if ui.checkbox(&mut on, m).changed() {
                                            if on {
                                                col.push(m.into());
                                            } else {
                                                col.retain(|c| c != m);
                                            }
                                            dirty = true;
                                        }
                                    }
                                });
                                ui.separator();
                            }
                        });

                        ui.separator();
                        ui.heading("Workspaces / window / taskbar");
                        dirty |= int_field(ui, "Workspace count", &mut s.ws_mod_count);
                        dirty |= field(ui, "Workspace format", &mut s.ws_format);
                        dirty |= field(ui, "Empty desktop label", &mut s.win_empty);
                        dirty |= int_field(ui, "Window title max length", &mut s.win_max_length);
                        dirty |= int_field(ui, "Taskbar entry max length", &mut s.taskbar_max_length);
                        dirty |= combo(ui, "tbscope", "Taskbar scope", &mut s.taskbar_scope, &["monitor", "workspace", "all"]);
                        dirty |= combo(ui, "tboverflow", "Taskbar overflow", &mut s.taskbar_overflow, &["shrink", "scroll", "none"]);
                        dirty |= int_field(ui, "Taskbar min width", &mut s.taskbar_min_width);
                        dirty |= int_field(ui, "Taskbar max width", &mut s.taskbar_max_width);
                        dirty |= int_field(ui, "Taskbar scroll step", &mut s.taskbar_scroll_step);

                        ui.separator();
                        ui.heading("Module formats and intervals");
                        dirty |= field(ui, "Volume format", &mut s.vol_format);
                        dirty |= field(ui, "Volume muted label", &mut s.vol_format_muted);
                        dirty |= int_field(ui, "Volume interval (s)", &mut s.vol_interval);
                        dirty |= field(ui, "Clock format", &mut s.clock_format);
                        dirty |= int_field(ui, "Clock interval (s)", &mut s.clock_interval);
                        dirty |= field(ui, "CPU format", &mut s.cpu_format);
                        dirty |= int_field(ui, "CPU interval (s)", &mut s.cpu_interval);
                        dirty |= field(ui, "Memory format", &mut s.mem_format);
                        dirty |= int_field(ui, "Memory interval (s)", &mut s.mem_interval);
                        dirty |= field(ui, "Network online format", &mut s.net_format_online);
                        dirty |= field(ui, "Network offline format", &mut s.net_format_offline);
                        dirty |= int_field(ui, "Network interval (s)", &mut s.net_interval);
                    }
                    Tab::Bindings => {
                        ui.heading("Default apps");
                        dirty |= field(ui, "Terminal argv (comma separated)", &mut s.terminal_argv);
                        dirty |= field(ui, "Filebrowser argv (comma separated)", &mut s.filebrowser_argv);

                        ui.separator();
                        ui.heading("Bindings");
                        let mut remove: Option<usize> = None;
                        for (i, b) in s.bindings.iter_mut().enumerate() {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Key");
                                    if ui.text_edit_singleline(&mut b.key).changed() {
                                        dirty = true;
                                    }
                                    if ui.button("Remove").clicked() {
                                        remove = Some(i);
                                    }
                                });
                                let mut kind_label = match &b.kind {
                                    BindKind::App(_) => "Launch default app",
                                    BindKind::Spawn(_) => "Spawn command",
                                    BindKind::Action(_) => "Window manager action",
                                }
                                .to_string();
                                ui.horizontal(|ui| {
                                    ui.label("Type");
                                    egui::ComboBox::from_id_source(format!("kind{i}"))
                                        .selected_text(kind_label.clone())
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_value(&mut kind_label, "Launch default app".into(), "Launch default app").clicked() {
                                                b.kind = BindKind::App(AppTarget::Terminal);
                                                dirty = true;
                                            }
                                            if ui.selectable_value(&mut kind_label, "Spawn command".into(), "Spawn command").clicked() {
                                                b.kind = BindKind::Spawn(String::new());
                                                dirty = true;
                                            }
                                            if ui.selectable_value(&mut kind_label, "Window manager action".into(), "Window manager action").clicked() {
                                                b.kind = BindKind::Action("close".into());
                                                dirty = true;
                                            }
                                        });
                                });
                                match &mut b.kind {
                                    BindKind::App(target) => {
                                        ui.horizontal(|ui| {
                                            ui.label("App");
                                            egui::ComboBox::from_id_source(format!("apptarget{i}"))
                                                .selected_text(if *target == AppTarget::Terminal { "terminal" } else { "filebrowser" })
                                                .show_ui(ui, |ui| {
                                                    if ui.selectable_value(target, AppTarget::Terminal, "terminal").changed() {
                                                        dirty = true;
                                                    }
                                                    if ui.selectable_value(target, AppTarget::Filebrowser, "filebrowser").changed() {
                                                        dirty = true;
                                                    }
                                                });
                                        });
                                    }
                                    BindKind::Spawn(csv) => {
                                        ui.horizontal(|ui| {
                                            ui.label("Command (argv, comma separated)");
                                            if ui.text_edit_singleline(csv).changed() {
                                                dirty = true;
                                            }
                                        });
                                    }
                                    BindKind::Action(action) => {
                                        ui.horizontal(|ui| {
                                            ui.label("Action");
                                            egui::ComboBox::from_id_source(format!("action{i}"))
                                                .selected_text(action.clone())
                                                .show_ui(ui, |ui| {
                                                    for a in ACTIONS {
                                                        if ui.selectable_value(action, a.to_string(), a).changed() {
                                                            dirty = true;
                                                        }
                                                    }
                                                });
                                        });
                                    }
                                }
                            });
                        }
                        if let Some(i) = remove {
                            s.bindings.remove(i);
                            dirty = true;
                        }
                        if ui.button("+ Add binding").clicked() {
                            s.bindings.push(BindingRow { key: "mod+".into(), kind: BindKind::Spawn(String::new()) });
                            dirty = true;
                        }
                    }
                    Tab::Autostart => {
                        ui.heading("Autostart");
                        ui.label("exec_once — one command per line");
                        dirty |= ui.add(egui::TextEdit::multiline(&mut s.exec_once).desired_rows(6)).changed();
                        ui.label("exec — one command per line");
                        dirty |= ui.add(egui::TextEdit::multiline(&mut s.exec_always).desired_rows(6)).changed();
                    }
                }
            });
        });

        if dirty {
            self.regen();
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1180.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "charawc-editor",
        options,
        Box::new(|_cc| Box::new(App::new())),
    )
}
