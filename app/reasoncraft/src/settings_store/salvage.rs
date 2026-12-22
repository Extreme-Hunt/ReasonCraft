//! Reading settings of which a part has a wrong type: that part takes its
//! default, the rest is kept.

use std::fmt;

use ron::value::RawValue;
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};

use crate::settings::Settings;

/// The settings in `text` (RON). A field, at any depth, or a list entry
/// that does not fit is left out; `None` when `text` is no settings at all
/// (cut short, say).
pub fn parse(text: &str) -> Option<Settings> {
    let fits = |text: &str| ron::from_str::<Settings>(text).is_ok();
    ron::from_str(&salvage(text, &fits)?).ok()
}

/// `text` without the parts that keep it from being what `fits` takes.
fn salvage(text: &str, fits: &dyn Fn(&str) -> bool) -> Option<String> {
    if fits(text) {
        return Some(text.to_owned());
    }
    let kept = if let Ok(Fields(fields)) = ron::from_str(text) {
        let fields = fields.iter().filter_map(|(name, value)| {
            let alone = |value: &str| fits(&format!("({name}:{value})"));
            let value = salvage(value.get_ron(), &alone)?;
            Some(format!("{name}:{value}"))
        });
        format!("({})", fields.collect::<Vec<_>>().join(","))
    } else {
        let items: Vec<Box<RawValue>> = ron::from_str(text).ok()?;
        let alone = |value: &str| fits(&format!("[{value}]"));
        let items = items.iter().filter_map(|v| salvage(v.get_ron(), &alone));
        format!("[{}]", items.collect::<Vec<_>>().join(","))
    };
    fits(&kept).then_some(kept)
}

/// The fields of any RON struct, their values unread.
struct Fields(Vec<(String, Box<RawValue>)>);

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct AnyStruct;
        impl<'de> Visitor<'de> for AnyStruct {
            type Value = Fields;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a struct")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields, A::Error> {
                let mut fields = Vec::new();
                while let Some(field) = map.next_entry()? {
                    fields.push(field);
                }
                Ok(Fields(fields))
            }
        }
        d.deserialize_struct("", &[], AnyStruct)
    }
}
