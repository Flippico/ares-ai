use serde_json::{Map, Value};

use crate::apps::Error;

const KEY: &str = "skillOverrides";

pub type Overrides = Map<String, Value>;

pub fn read(settings: &Value) -> Result<Option<Overrides>, Error> {
    let root = settings.as_object().ok_or(Error::Shape)?;
    let Some(list) = root.get(KEY) else {
        return Ok(None);
    };
    let list = list.as_object().ok_or(Error::Shape)?;
    Ok(Some(list.clone()))
}

pub fn change(
    settings: &mut Value,
    changes: &[(String, Option<Value>)],
    keeps_list: bool,
) -> Result<(), Error> {
    let mut list = read(settings)?.unwrap_or_default();
    for (name, value) in changes {
        match value {
            Some(value) => {
                list.insert(name.clone(), value.clone());
            }
            None => {
                list.shift_remove(name);
            }
        }
    }
    let root = settings.as_object_mut().ok_or(Error::Shape)?;
    if list.is_empty() && !keeps_list {
        root.shift_remove(KEY);
    } else {
        root.insert(KEY.to_owned(), Value::Object(list));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn changed(mut settings: Value, value: Option<Value>, keeps_list: bool) -> Value {
        let changes = [("deploy".to_owned(), value)];
        change(&mut settings, &changes, keeps_list).unwrap();
        settings
    }

    #[test]
    fn changes_only_one_skill() {
        let off = Some(json!("off"));
        let before = json!({ "skillOverrides": { "lint": "name-only" }, "model": "opus" });
        let after = changed(before.clone(), off.clone(), true);
        let expected = json!({ "lint": "name-only", "deploy": "off" });
        assert_eq!(after["skillOverrides"], expected);
        assert_eq!(after["model"], "opus");
        assert_eq!(changed(after, None, true), before);
        let new = changed(json!({}), off, false);
        assert_eq!(new, json!({ "skillOverrides": { "deploy": "off" } }));
        assert_eq!(changed(new.clone(), None, false), json!({}));
        assert_eq!(changed(new, None, true), json!({ "skillOverrides": {} }));
    }

    #[test]
    fn refuses_unexpected_shapes() {
        for mut settings in [json!([]), json!({ "skillOverrides": [] })] {
            let before = settings.clone();
            assert!(read(&settings).is_err());
            assert!(change(&mut settings, &[], false).is_err());
            assert_eq!(settings, before);
        }
    }
}
