//! Savannah's settings: one JSON file, `<data>/savannah.json`, read by the
//! native code here and written by both it and the plugin. Unknown keys are
//! kept, so either side can add one without the other knowing.

#![deny(unsafe_code, unused_must_use, unreachable_patterns)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

use serde_json::{Map, Value, json};

pub mod accent;
pub mod icon;
pub mod right_width;

pub const FILE: &str = "savannah.json";
pub const NAV_ICON_RANGE: (f32, f32) = (8.0, 24.0);
pub const NAV_ICON_DEFAULT: f32 = 13.5;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Points across the marks at the top of the sidebar. `None` is Ardia's own look.
    pub nav_icon: Option<f32>,
    /// The profile's colours along the address bar's foot while a page loads.
    pub loading_glow: bool,
    /// Savannah's small site panel in place of Ardia's Site Controls.
    pub compact_panel: bool,
    /// The colour wheel in the theme editor, in place of Ardia's colour pad,
    /// for a profile with no choice of its own in `wheel_profiles`.
    pub color_wheel: bool,
    pub wheel_profiles: BTreeMap<String, bool>,
    /// Accents worked out as Savannah does.
    pub accent_colors: bool,
    /// The accent in the glass of every pop-up.
    pub tinted_glass: bool,
    /// The pop-ups' shape: an icon in a tile, toasts at the page's corner.
    pub pop_ups: bool,
    /// Pop-ups and the new tab bar come in on a spring.
    pub pop_in: bool,
    /// ⌘T opens an empty bar in the middle of the page.
    pub new_tab_bar: bool,
    /// What stands under it before anything is typed.
    pub start_pages: StartPages,
    /// How far over the page's middle the bar stands, in hundredths of the page,
    /// and how wide it is.
    pub bar_lift: f32,
    pub bar_width: f32,
    /// How wide the address opens.
    pub address_width: f32,
    /// How much of the sidebar's colour the pop-ups' glass has, and how solid
    /// it is, in hundredths.
    pub glass_color: f32,
    pub glass_solid: f32,
    /// ⌃⌘T opens the terminal, this wide.
    pub terminal: bool,
    pub terminal_width: f32,
    /// The agents each profile has in it, the one used last first.
    pub terminal_agents: BTreeMap<String, Vec<String>>,
    /// The address opens longer than the sidebar is wide, with no "i".
    pub long_address: bool,
    /// Hosts Spoof Mode is on for: (host, with its subdomains).
    pub spoof_sites: Vec<(String, bool)>,
    /// Whether Spoof Mode says what a site is being shown, and as which: a tab, or a full screen.
    pub spoof_shares: bool,
    pub share_as_tab: bool,
}

/// A site's host as every reader has it: small letters and no dot at the end.
/// None for what no page's host can be.
fn site_named(host: &str) -> Option<String> {
    let host = host.trim().to_lowercase();
    let host = host.trim_end_matches('.');
    let part = |part: &str| {
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
        !part.is_empty() && part.chars().all(fits)
    };
    let address = |inside: &str| {
        let fits = |c: char| c.is_ascii_hexdigit() || matches!(c, ':' | '.');
        !inside.is_empty() && inside.chars().all(fits)
    };
    let known = match host.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        Some(inside) => address(inside),
        None => host.split('.').all(part),
    };
    known.then(|| host.to_owned())
}

/// The site a web page is on, `www.` and all. Ardia's `host_of` drops that,
/// and a rule for `example.com` alone doesn't cover `www.example.com`.
pub fn site_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    if !["http", "https"].iter().any(|web| scheme.eq_ignore_ascii_case(web)) {
        return None;
    }
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    let host = authority.rsplit('@').next()?;
    let port = |port: &str| port.chars().all(|c| c.is_ascii_digit());
    site_named(match host.rsplit_once(':') {
        Some((host, end)) if port(end) => host,
        _ => host,
    })
}

/// The pages offered before anything is typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartPages {
    /// The first pinned tabs, and recent pages where there are too few.
    #[default]
    Pinned,
    Recent,
    /// As many again of both.
    Both,
    None,
}

impl StartPages {
    fn from_json(doc: &Value) -> Self {
        match doc.get("startPages").and_then(Value::as_str) {
            Some("recent") => StartPages::Recent,
            Some("both") => StartPages::Both,
            Some("none") => StartPages::None,
            _ => StartPages::Pinned,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::from_json(&json!({}))
    }
}

fn names(list: &Value) -> Vec<String> {
    let names = list.as_array().into_iter().flatten();
    names.filter_map(|name| Some(name.as_str()?.to_owned())).collect()
}

impl Settings {
    pub fn from_json(doc: &Value) -> Self {
        let flag = |key: &str| doc.get(key).and_then(Value::as_bool).unwrap_or(true);
        let number = |key: &str, least: f32, most: f32, standard: f32| {
            doc.get(key)
                .and_then(Value::as_f64)
                .map_or(standard, |value| (value as f32).clamp(least, most))
        };
        let nav_icon = match doc.get("navIconSize") {
            Some(size) if size.is_number() => {
                let (least, most) = NAV_ICON_RANGE;
                Some(number("navIconSize", least, most, NAV_ICON_DEFAULT))
            }
            Some(_) => None,
            None => Some(NAV_ICON_DEFAULT),
        };
        let list =
            |value: Option<&Value>| value.and_then(Value::as_array).cloned().unwrap_or_default();
        Settings {
            nav_icon,
            loading_glow: flag("loadingGlow"),
            compact_panel: flag("compactSitePanel"),
            color_wheel: flag("colorWheel"),
            wheel_profiles: doc
                .get("wheelProfiles")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .filter_map(|(profile, on)| Some((profile.clone(), on.as_bool()?)))
                .collect(),
            accent_colors: flag("accentColors"),
            tinted_glass: flag("tintedGlass"),
            pop_ups: flag("popUps"),
            pop_in: flag("popIn"),
            new_tab_bar: flag("newTabBar"),
            start_pages: StartPages::from_json(doc),
            long_address: flag("longAddress"),
            bar_lift: number("barLift", 0.0, 35.0, 0.0),
            bar_width: number("barWidth", 440.0, 960.0, 640.0),
            address_width: number("addressWidth", 380.0, 900.0, 500.0),
            glass_color: number("glassColor", 0.0, 200.0, 100.0),
            // Off on Windows until agents can use the browser there.
            terminal: doc.get("terminal").and_then(Value::as_bool).unwrap_or(!cfg!(windows)),
            terminal_agents: doc
                .get("terminalAgents")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .map(|(profile, agents)| (profile.clone(), names(agents)))
                .collect(),
            terminal_width: number("terminalWidth", 320.0, 900.0, 460.0),
            glass_solid: number("glassSolid", 40.0, 100.0, 74.0),
            spoof_sites: list(doc.pointer("/spoof/sites"))
                .iter()
                .filter_map(|site| {
                    let host = site_named(site.get("host")?.as_str()?)?;
                    let subdomains = site.get("subdomains").and_then(Value::as_bool);
                    Some((host, subdomains.unwrap_or(false)))
                })
                .collect(),
            spoof_shares: doc
                .pointer("/spoof/features/screenshare")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            share_as_tab: doc.pointer("/spoof/shareAs") == Some(&json!("tab")),
        }
    }

    /// Whether `profile`'s theme is edited with the colour wheel.
    pub fn wheel_for(&self, profile: &str) -> bool {
        self.wheel_profiles
            .get(profile)
            .copied()
            .unwrap_or(self.color_wheel)
    }

    /// The rule that has Spoof Mode on for `host`, if any. A parent site's comes
    /// before the host's own, since only the parent's keeps it on without the other.
    pub fn spoof_rule(&self, host: &str) -> Option<&(String, bool)> {
        let host = site_named(host)?;
        let mut rules = self.spoof_sites.iter().filter(|rule| covers(rule, &host));
        let first = rules.next()?;
        let parent = |rule: &&(String, bool)| rule.0 != host;
        Some(std::iter::once(first).chain(rules).find(parent).unwrap_or(first))
    }
}

/// Whether the rule goes for `host`: its own site, or one under it if it says so.
fn covers((site, subdomains): &(String, bool), host: &str) -> bool {
    match host.strip_suffix(site.as_str()) {
        Some("") => true,
        Some(under) => *subdomains && under.ends_with('.'),
        None => false,
    }
}

type Listener = Arc<dyn Fn() + Send + Sync>;

static PATH: RwLock<Option<PathBuf>> = RwLock::new(None);
static CURRENT: LazyLock<RwLock<Arc<Settings>>> = LazyLock::new(RwLock::default);
static LISTENERS: Mutex<Vec<Listener>> = Mutex::new(Vec::new());
static WRITING: Mutex<()> = Mutex::new(());
static CHANGES: AtomicU64 = AtomicU64::new(0);
static OPENED: AtomicBool = AtomicBool::new(false);

/// The settings now. Cheap enough to ask for while drawing.
pub fn get() -> Arc<Settings> {
    CURRENT
        .read()
        .map(|now| Arc::clone(&now))
        .unwrap_or_default()
}

/// Whether a feature is on. None is before the file is opened, so Ardia's own
/// tests, which never open one, see Ardia.
pub fn on(feature: impl FnOnce(&Settings) -> bool) -> bool {
    !cfg!(test) && OPENED.load(Ordering::Relaxed) && feature(&get())
}

/// Goes up with every change: Ardia's kept looks are made anew by it.
pub fn revision() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// Calls `listener` after every change, from whichever thread saw it. No lock is
/// held then, so it may read and change the settings itself.
pub fn on_change(listener: impl Fn() + Send + Sync + 'static) {
    if let Ok(mut listeners) = LISTENERS.lock() {
        listeners.push(Arc::new(listener));
    }
}

pub fn open(path: PathBuf) {
    OPENED.store(true, Ordering::Relaxed);
    read_from(path);
}

/// Settings from `path` with no feature turned on by it: for a test, which
/// shares its process with Ardia's.
pub fn read_from(path: PathBuf) {
    if let Ok(mut slot) = PATH.write() {
        *slot = Some(path);
    }
    CHANGES.fetch_add(1, Ordering::Relaxed);
    reload();
}

fn document() -> Option<Map<String, Value>> {
    let path = PATH.read().ok()?.clone()?;
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(Value::Object(doc)) => Some(doc),
            _ => None,
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(Map::new()),
        Err(_) => None,
    }
}

/// Reads the file again. One that is half written or broken changes nothing.
pub fn reload() {
    // One at a time with `update`, or what was read before a change shows after it.
    let changed = WRITING.lock().is_ok_and(|_one_at_a_time| {
        document().is_some_and(|doc| show(Settings::from_json(&Value::Object(doc))))
    });
    if changed {
        tell();
    }
}

/// Makes `next` the settings now: whether they are others than before.
fn show(next: Settings) -> bool {
    let changed = CURRENT.write().is_ok_and(|mut now| {
        let changed = **now != next;
        *now = Arc::new(next);
        changed
    });
    if changed {
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
    changed
}

fn tell() {
    let listeners = LISTENERS.lock().map(|all| all.clone()).unwrap_or_default();
    listeners.iter().for_each(|listener| listener());
}

/// Changes the file through `edit`, keeping every key it doesn't touch, and
/// shows the result at once. A file that can't be read or written is left alone.
pub fn update(edit: impl FnOnce(&mut Map<String, Value>)) -> bool {
    let changed = write(edit);
    if changed == Some(true) {
        tell();
    }
    changed.is_some()
}

/// Whether the settings are others now, or None where nothing was written.
fn write(edit: impl FnOnce(&mut Map<String, Value>)) -> Option<bool> {
    let _one_at_a_time = WRITING.lock().ok()?;
    let mut doc = document()?;
    let path = PATH.read().ok()?.clone()?;
    edit(&mut doc);
    let doc = Value::Object(doc);
    let staged = path.with_extension("json.native");
    std::fs::write(&staged, format!("{doc:#}\n"))
        .and_then(|()| std::fs::rename(&staged, &path))
        .ok()?;
    Some(show(Settings::from_json(&doc)))
}

/// The object at `key`, put there if there is none, to change in place.
fn child<'a>(doc: &'a mut Map<String, Value>, key: &str) -> &'a mut Value {
    let value = doc.entry(key).or_insert_with(|| json!({}));
    if !value.is_object() {
        *value = json!({});
    }
    value
}

/// Picks the colour wheel, or Ardia's own editor, for one profile's theme.
pub fn set_wheel(profile: &str, on: bool) -> bool {
    update(|doc| child(doc, "wheelProfiles")[profile] = json!(on))
}

/// Turns our new tab bar on or off by what is picked in Ardia's own settings:
/// a style for the command bar, ours or one of Ardia's, or a page in its place.
pub fn follow(patch: &[(String, Value)], from_sync: bool) {
    if from_sync || !OPENED.load(Ordering::Relaxed) {
        return;
    }
    if let Some(ours) = bar_after(patch)
        && ours != get().new_tab_bar
    {
        update(|doc| {
            doc.insert("newTabBar".to_owned(), json!(ours));
        });
    }
}

fn bar_after(patch: &[(String, Value)]) -> Option<bool> {
    let picked = |name: &str| {
        let (_, value) = patch.iter().find(|(key, _)| key == name)?;
        value.as_str()
    };
    match (picked("newTabCommandBar"), picked("newTabOpens")) {
        (Some(style), _) => Some(style == "savannah"),
        (None, Some("page")) => Some(false),
        _ => None,
    }
}

/// As wide as it may be, for a terminal dragged to `width`.
pub fn terminal_width(width: f32) -> f32 {
    Settings::from_json(&json!({ "terminalWidth": width })).terminal_width
}

/// How wide the terminal was dragged.
pub fn set_terminal_width(width: f32) -> bool {
    update(|doc| {
        doc.insert("terminalWidth".to_owned(), json!(width.round()));
    })
}

/// Has `agent` in `profile`'s terminal, before the others.
pub fn use_agent(profile: &str, agent: &str) -> bool {
    let first = |agents: &Vec<String>| agents.first().is_some_and(|first| first == agent);
    if get().terminal_agents.get(profile).is_some_and(first) {
        return true;
    }
    update(|doc| {
        let agents = &mut child(doc, "terminalAgents")[profile];
        let mut order = names(agents);
        order.retain(|other| other != agent);
        order.insert(0, agent.to_owned());
        *agents = json!(order);
    })
}

/// What sites Spoof Mode is on for are told a share is, from now on.
pub fn set_share_as_tab(tab: bool) -> bool {
    update(|doc| child(doc, "spoof")["shareAs"] = json!(if tab { "tab" } else { "screen" }))
}

/// Turns Spoof Mode on or off for `host`: after it, `spoof_rule` has one or has
/// none. Off removes every rule that covers it, so a rule for a parent domain
/// goes for all of its subdomains.
pub fn set_spoof(host: &str, on: bool) -> bool {
    let Some(host) = site_named(host) else {
        return false;
    };
    update(|doc| spoof_in(doc, &host, on))
}

fn spoof_in(doc: &mut Map<String, Value>, host: &str, on: bool) {
    let rule = |site: &Value| Settings::from_json(&json!({ "spoof": { "sites": [site] } }));
    let covered = |site: &Value| rule(site).spoof_rule(host).is_some();
    let spoof = child(doc, "spoof");
    let sites = spoof.get("sites").and_then(Value::as_array);
    let mut sites = sites.cloned().unwrap_or_default();
    if !on {
        sites.retain(|site| !covered(site));
    } else if !sites.iter().any(covered) {
        sites.push(json!({ "host": host, "subdomains": false }));
    }
    spoof["sites"] = Value::Array(sites);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings are the process's: tests that open a file take turns.
    static FILE_IN_USE: Mutex<()> = Mutex::new(());

    #[test]
    fn an_empty_file_gives_savannahs_defaults() {
        let settings = Settings::default();
        assert_eq!(settings.nav_icon, Some(NAV_ICON_DEFAULT));
        assert!(settings.loading_glow && settings.compact_panel && settings.color_wheel);
        assert!(settings.spoof_sites.is_empty());
        assert!(settings.spoof_shares && !settings.share_as_tab);
    }

    #[test]
    fn sizes_are_clamped_and_null_means_ardias_own() {
        let size = |value: Value| Settings::from_json(&json!({ "navIconSize": value })).nav_icon;
        assert_eq!(size(json!(2)), Some(NAV_ICON_RANGE.0));
        assert_eq!(size(json!(99)), Some(NAV_ICON_RANGE.1));
        assert_eq!(size(Value::Null), None);
    }

    #[test]
    fn the_terminal_waits_to_be_turned_on_only_on_windows() {
        assert_eq!(Settings::default().terminal, !cfg!(windows));
        for on in [true, false] {
            assert_eq!(Settings::from_json(&json!({ "terminal": on })).terminal, on);
        }
    }

    #[test]
    fn a_profiles_agents_are_read_in_their_order() {
        let settings = Settings::from_json(&json!({
            "terminalAgents": { "work": ["codex", 3, "claude"], "odd": "claude" },
        }));
        assert_eq!(settings.terminal_agents["work"], ["codex", "claude"]);
        assert!(settings.terminal_agents["odd"].is_empty());
    }

    #[test]
    fn a_profile_with_no_wheel_choice_follows_the_old_switch() {
        assert!(Settings::default().wheel_for("work"));
        let settings = |standard: bool| {
            Settings::from_json(&json!({
                "colorWheel": standard,
                "wheelProfiles": { "on": true, "off": false, "odd": "yes" },
            }))
        };
        for standard in [true, false] {
            let settings = settings(standard);
            assert!(settings.wheel_for("on") && !settings.wheel_for("off"));
            assert_eq!(settings.wheel_for("odd"), standard);
            assert_eq!(settings.wheel_for("other"), standard);
        }
        let broken = Settings::from_json(&json!({ "colorWheel": false, "wheelProfiles": 3 }));
        assert!(!broken.wheel_for("on"));
    }

    #[test]
    fn a_spoof_rule_covers_its_subdomains_only_when_it_says_so() {
        let settings = Settings::from_json(&json!({ "spoof": { "sites": [
            { "host": "Example.com", "subdomains": true },
            { "host": "one.test", "subdomains": false },
        ] } }));
        assert!(settings.spoof_rule("example.com").is_some());
        assert!(settings.spoof_rule("a.b.EXAMPLE.com").is_some());
        assert!(settings.spoof_rule("notexample.com").is_none());
        assert!(settings.spoof_rule("one.test").is_some());
        assert!(settings.spoof_rule("a.one.test").is_none());
    }

    #[test]
    fn changes_keep_unknown_keys_and_broken_files_change_nothing() {
        let _alone = FILE_IN_USE.lock().unwrap();
        let path = std::env::temp_dir().join(format!("savannah-{}.json", std::process::id()));
        std::fs::write(
            &path,
            r#"{"future":{"kept":1},"spoof":{"identity":"edge"}}"#,
        )
        .unwrap();
        open(path.clone());
        assert!(set_spoof("a.test", true));
        assert!(get().spoof_rule("a.test").is_some());
        assert!(get().spoof_rule("x.a.test").is_none());
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(doc["future"]["kept"], 1);
        assert_eq!(doc["spoof"]["identity"], "edge");
        assert!(set_spoof("a.test", false));
        assert!(get().spoof_sites.is_empty());
        assert!(set_spoof("c.test", true));
        assert!(set_share_as_tab(true) && get().share_as_tab);
        assert!(set_wheel("home", false) && set_wheel("work", true));
        assert!(!get().wheel_for("home") && get().wheel_for("work"));
        assert!(get().wheel_for("other"));
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(doc["wheelProfiles"], json!({ "home": false, "work": true }));
        assert_eq!(doc["future"]["kept"], 1);
        assert_eq!(doc.get("colorWheel"), None);
        std::fs::write(&path, "{ half").unwrap();
        reload();
        assert!(get().spoof_rule("c.test").is_some());
        assert!(!set_spoof("b.test", true));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ half");
        std::fs::remove_file(path).unwrap();
    }

    /// The cases the plugin and its worker are held to as well (`laws.test.mjs`).
    #[test]
    fn the_shared_cases_read_as_they_say() {
        let cases = include_str!("../test/fixtures/settings-cases.json");
        let cases: Value = serde_json::from_str(cases).unwrap();
        for case in cases["documents"].as_array().unwrap() {
            let settings = Settings::from_json(&case["document"]);
            let name = &case["name"];
            for (key, value) in case["reads"].as_object().unwrap() {
                let float = |value: f32| json!(f64::from(value));
                let read = match key.as_str() {
                    "navIconSize" => settings.nav_icon.map_or(Value::Null, float),
                    "barLift" => float(settings.bar_lift),
                    "barWidth" => float(settings.bar_width),
                    "addressWidth" => float(settings.address_width),
                    "glassColor" => float(settings.glass_color),
                    "glassSolid" => float(settings.glass_solid),
                    "terminalWidth" => float(settings.terminal_width),
                    "loadingGlow" => json!(settings.loading_glow),
                    "terminal" => json!(settings.terminal),
                    "startPages" => json!(format!("{:?}", settings.start_pages).to_lowercase()),
                    other => panic!("{other} isn't compared"),
                };
                let same = read == *value || read.as_f64().is_some_and(|r| Some(r) == value.as_f64());
                assert!(same, "{name}: {key} is {read}, not {value}");
            }
        }
        for case in cases["sites"].as_array().unwrap() {
            let settings = Settings::from_json(&json!({ "spoof": { "sites": case["sites"] } }));
            for (key, on) in [("on", true), ("off", false)] {
                for url in case[key].as_array().unwrap() {
                    let site = site_of(url.as_str().unwrap());
                    let rule = site.as_deref().and_then(|site| settings.spoof_rule(site));
                    assert_eq!(rule.is_some(), on, "{}: {url}", case["name"]);
                }
            }
        }
    }

    /// Every list of up to three of these rules, in every order, and every host.
    #[test]
    fn spoof_mode_turned_on_is_on_and_turned_off_is_off() {
        let hosts = ["a.test", "www.a.test", "x.www.a.test", "b.test", "nota.test"];
        let mut rules = vec![json!(3), json!({ "host": "" }), json!({ "host": "A.test." })];
        for host in &hosts[..4] {
            for subdomains in [true, false] {
                rules.push(json!({ "host": host, "subdomains": subdomains, "kept": 1 }));
            }
        }
        let mut lists = vec![Vec::new()];
        for from in 0.. {
            let Some(list) = lists.get(from).cloned() else { break };
            if list.len() < 3 {
                lists.extend(rules.iter().map(|rule| [&list[..], &[rule.clone()]].concat()));
            }
        }
        let sites = |doc: &Map<String, Value>| Settings::from_json(&json!(doc)).spoof_sites;
        for (list, host, on) in lists.iter().flat_map(|list| {
            hosts.iter().flat_map(move |host| [(list, *host, true), (list, *host, false)])
        }) {
            let mut doc = Map::from_iter([("spoof".to_owned(), json!({ "sites": list }))]);
            let before = sites(&doc);
            spoof_in(&mut doc, host, on);
            let now = Settings::from_json(&json!(doc));
            let rule = now.spoof_rule(host);
            assert_eq!(rule.is_some(), on, "{list:?} {host}");
            // The rule named is a parent's whenever a parent's is there.
            let parent = |rule: &&(String, bool)| rule.0 != host && covers(rule, host);
            assert_eq!(
                now.spoof_sites.iter().any(|rule| parent(&rule)),
                rule.is_some_and(|rule| rule.0 != host),
            );
            // Nothing else is touched.
            let others = |sites: Vec<(String, bool)>| -> Vec<_> {
                sites.into_iter().filter(|rule| !covers(rule, host)).collect()
            };
            assert_eq!(others(before), others(now.spoof_sites));
        }
    }

    #[test]
    fn a_site_is_the_whole_host_of_a_web_page_only() {
        for (url, site) in [
            ("https://www.Example.com/a@b:3", Some("www.example.com")),
            ("HTTP://me:pw@one.test.:8080?x", Some("one.test")),
            ("http://localhost:3000", Some("localhost")),
            ("http://[::1]:80/", Some("[::1]")),
            ("http://[::1]", Some("[::1]")),
            ("file:///etc/hosts", None),
            ("ardia://settings", None),
            ("https://", None),
            ("example.com", None),
        ] {
            assert_eq!(site_of(url).as_deref(), site, "{url}");
        }
    }

    /// Settings read while they are written are never older than a change
    /// already seen, and a listener may use them itself.
    #[test]
    fn a_listener_may_change_the_settings_and_nothing_older_comes_back() {
        let _alone = FILE_IN_USE.lock().unwrap();
        let path = std::env::temp_dir().join(format!("savannah-l-{}.json", std::process::id()));
        std::fs::write(&path, "{}").unwrap();
        read_from(path.clone());
        on_change(|| {
            if get().terminal_width == 777.0 {
                assert!(set_terminal_width(778.0));
            }
        });
        assert!(set_terminal_width(777.0));
        assert_eq!(get().terminal_width, 778.0);
        // A read waits for a change that is being written, so it can't have begun before it.
        let writing = WRITING.lock().unwrap();
        let (told, read) = std::sync::mpsc::channel();
        let reading = std::thread::spawn(move || {
            let _ = told.send(());
            reload();
            let _ = told.send(());
        });
        read.recv().unwrap();
        let early = read.recv_timeout(std::time::Duration::from_millis(200));
        drop(writing);
        reading.join().unwrap();
        assert!(early.is_err(), "it read in the middle of a change");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn picking_a_style_or_a_page_in_ardias_settings_decides_on_our_bar() {
        let after = |pairs: &[(&str, &str)]| {
            let patch: Vec<_> = pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), json!(value)))
                .collect();
            bar_after(&patch)
        };
        let opens = ("newTabOpens", "commandBar");
        assert_eq!(after(&[("newTabCommandBar", "savannah"), opens]), Some(true));
        assert_eq!(after(&[("newTabCommandBar", "compact"), opens]), Some(false));
        assert_eq!(after(&[("newTabOpens", "page")]), Some(false));
        assert_eq!(after(&[opens]), None);
        assert_eq!(after(&[("theme", "dark")]), None);
    }

    #[test]
    fn a_new_tab_starts_with_the_pinned_tabs_unless_told_otherwise() {
        let start = |value: Value| Settings::from_json(&json!({ "startPages": value })).start_pages;
        assert_eq!(Settings::default().start_pages, StartPages::Pinned);
        assert_eq!(start(json!("both")), StartPages::Both);
        assert_eq!(start(json!("recent")), StartPages::Recent);
        assert_eq!(start(json!("none")), StartPages::None);
        assert_eq!(start(json!(3)), StartPages::Pinned);
    }
}
