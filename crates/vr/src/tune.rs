//! Live tuning: numbers the VR interface reads by name as it uses them, so a size, a distance, a
//! fade or a threshold can be changed while the headset is worn, with no rebuild.
//!
//! A constant stays a constant (its value is the default, and what tests and `const` contexts
//! read); where it is used at run time it is read through [`tune!`](crate::tune!), which gives what was set
//! for it ([`load`]) or else the constant. Its name is the module's path and the constant's name
//! (`solidcraft_vr::browser_menu::CLOSE_AT`). Every name read so far is known ([`known`]), so the
//! host can write down what there is to tune.
//!
//! Nothing here reads files: the host ([`solidcraft_vr_ui`]'s `tune`) watches one and hands its
//! text to [`load`].

use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

/// The most values a tuning text sets (the rest are left out, and said so).
pub const MAX_VALUES: usize = 512;

/// The longest tuning text read (bytes).
pub const MAX_TEXT: usize = 64 * 1024;

#[derive(Default)]
struct Table {
    /// What was set, by name.
    set: BTreeMap<String, f64>,
    /// Every name read so far, with its default.
    known: BTreeMap<&'static str, f64>,
}

static TABLE: OnceLock<RwLock<Table>> = OnceLock::new();

fn table() -> &'static RwLock<Table> {
    TABLE.get_or_init(RwLock::default)
}

/// `value` as the number a tuned constant is ([`tune!`](crate::tune!) takes constants of any plain number type).
pub fn number(value: impl Into<f64>) -> f64 {
    value.into()
}

/// What `name` is now: what was set for it ([`load`]), else `default`. The name is known from then
/// on ([`known`]).
pub fn get(name: &'static str, default: f64) -> f64 {
    let Ok(table_now) = table().read() else { return default };
    if let Some(value) = table_now.set.get(name) {
        return *value;
    }
    if table_now.known.contains_key(name) {
        return default;
    }
    drop(table_now);
    if let Ok(mut table_now) = table().write() {
        table_now.known.insert(name, default);
    }
    default
}

/// What a tuning text set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
    /// How many values are set now.
    pub set: usize,
    /// Names in the text nothing has read yet (misspelt, or of code that has not run yet).
    pub unknown: Vec<String>,
    /// Entries left out: not a finite number, or past [`MAX_VALUES`].
    pub skipped: Vec<String>,
}

/// Set the values in `text`, a JSON object of name to number, in place of everything set before
/// (an empty object sets nothing: every constant is its own value again). A name starting with
/// `_` is a note and is passed over. Refused whole, with what is wrong, when it is too long or
/// not an object; what was set before then stays.
pub fn load(text: &str) -> Result<Loaded, String> {
    if text.len() > MAX_TEXT {
        return Err(format!("the tuning text is {} bytes; at most {MAX_TEXT} are read", text.len()));
    }
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("the tuning text is not JSON: {e}"))?;
    let Some(object) = value.as_object() else {
        return Err("the tuning text is not an object of name: number".to_string());
    };
    let mut loaded = Loaded::default();
    let mut set = BTreeMap::new();
    for (name, value) in object {
        if name.starts_with('_') {
            continue;
        }
        match value.as_f64().filter(|v| v.is_finite()) {
            Some(v) if set.len() < MAX_VALUES => {
                set.insert(name.clone(), v);
            }
            _ => loaded.skipped.push(name.clone()),
        }
    }
    let Ok(mut table_now) = table().write() else {
        return Err("the tuning table cannot be written".to_string());
    };
    loaded.set = set.len();
    loaded.unknown = set.keys().filter(|name| !table_now.known.contains_key(name.as_str())).cloned().collect();
    table_now.set = set;
    Ok(loaded)
}

/// Set `name` to `value` from now on, beside what else is set, or with `None` unset it (the
/// constant is its own value again): what a control in the headset changes. Whether it was done:
/// not for a number that is not one, nor for one more name past [`MAX_VALUES`].
pub fn set(name: &str, value: Option<f64>) -> bool {
    let Ok(mut table_now) = table().write() else { return false };
    match value {
        Some(v) if v.is_finite() && (table_now.set.len() < MAX_VALUES || table_now.set.contains_key(name)) => {
            table_now.set.insert(name.to_string(), v);
            true
        }
        Some(_) => false,
        None => {
            table_now.set.remove(name);
            true
        }
    }
}

/// What is set now as a tuning text ([`load`] reads it back): a JSON object of name to number.
pub fn text() -> String {
    let Ok(table_now) = table().read() else { return "{}".to_string() };
    let entries: serde_json::Map<String, serde_json::Value> = table_now.set.iter().map(|(name, value)| (name.clone(), serde_json::json!(value))).collect();
    serde_json::to_string_pretty(&serde_json::Value::Object(entries)).unwrap_or_else(|_| "{}".to_string())
}

/// Every name read so far: its default, and what it is now.
pub fn known() -> Vec<(&'static str, f64, f64)> {
    let Ok(table_now) = table().read() else { return Vec::new() };
    table_now.known.iter().map(|(name, default)| (*name, *default, table_now.set.get(*name).copied().unwrap_or(*default))).collect()
}

/// How many names are known ([`known`]): the host writes its list again when this grows.
pub fn known_count() -> usize {
    table().read().map_or(0, |table_now| table_now.known.len())
}

/// The value of the constant `$constant` now: what live tuning set for it, else the constant
/// itself (as `f64`). Its name is this module's path and the constant's name.
#[macro_export]
macro_rules! tune {
    ($constant:ident) => {
        $crate::tune::get(concat!(module_path!(), "::", stringify!($constant)), $crate::tune::number($constant))
    };
}
