//! Kinds of work item and the custom properties each carries (PRD 2.0
//! §8.1, #485): define them, and check a value against its property.

use std::collections::BTreeMap;

use api_types::{
    CreateWorkItemTypeRequest, CreateWorkPropertyRequest, WorkItemProperty, WorkItemType,
    WorkPropertyKind,
};
use db::work_types::{self as store, PropertyRow};
use sqlx::SqlitePool;

use crate::work_items::{clean_date, WorkItemError};

/// The longest type or property name, option and text value.
const MAX_NAME: usize = 40;
const MAX_OPTION: usize = 60;
const MAX_OPTIONS: usize = 50;
const MAX_TEXT: usize = 500;
/// The most properties one type carries.
const MAX_PROPERTIES: usize = 30;

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

fn clean_name(name: &str, what: &str) -> Result<String, WorkItemError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(invalid(format!(
            "{what} name is 1 to {MAX_NAME} characters"
        )));
    }
    Ok(name.to_owned())
}

/// The key a type named `name` is stored under: its letters and digits in
/// lower case, with `-` between words.
pub fn type_key(name: &str) -> String {
    let mut key = String::new();
    for word in name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if !key.is_empty() {
            key.push('-');
        }
        key.push_str(&word.to_lowercase());
    }
    key
}

fn new_id() -> Result<String, WorkItemError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make a property id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn property(row: PropertyRow) -> WorkItemProperty {
    WorkItemProperty {
        kind: WorkPropertyKind::parse(&row.kind).unwrap_or(WorkPropertyKind::Text),
        options: serde_json::from_str(&row.options).unwrap_or_default(),
        id: row.id,
        item_type: row.item_type,
        name: row.name,
        position: row.position,
    }
}

/// Every property, by id.
pub async fn properties(
    pool: &SqlitePool,
) -> Result<BTreeMap<String, WorkItemProperty>, WorkItemError> {
    Ok(store::list_properties(pool)
        .await?
        .into_iter()
        .map(|row| (row.id.clone(), property(row)))
        .collect())
}

/// Every type with its properties in order.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkItemType>, WorkItemError> {
    let properties = store::list_properties(pool).await?;
    Ok(store::list_types(pool)
        .await?
        .into_iter()
        .map(|t| WorkItemType {
            properties: properties
                .iter()
                .filter(|p| p.item_type == t.key)
                .cloned()
                .map(property)
                .collect(),
            key: t.key,
            name: t.name,
            built_in: t.built_in,
        })
        .collect())
}

/// The type `key` with its properties.
pub async fn get(pool: &SqlitePool, key: &str) -> Result<WorkItemType, WorkItemError> {
    list(pool)
        .await?
        .into_iter()
        .find(|t| t.key == key)
        .ok_or(WorkItemError::NotFound)
}

/// Adds a type named `request.name`.
pub async fn create(
    pool: &SqlitePool,
    request: CreateWorkItemTypeRequest,
    now: i64,
) -> Result<WorkItemType, WorkItemError> {
    let name = clean_name(&request.name, "a type")?;
    let key = type_key(&name);
    if key.is_empty() {
        return Err(invalid("a type name needs a letter or a digit"));
    }
    if store::get_type(pool, &key).await?.is_some() {
        return Err(invalid(format!("there is already a type called {name}")));
    }
    store::insert_type(pool, &key, &name, now).await?;
    get(pool, &key).await
}

/// Removes the type `key` and its properties. Task and Bug stay.
pub async fn delete(pool: &SqlitePool, key: &str) -> Result<(), WorkItemError> {
    match store::get_type(pool, key).await? {
        None => Err(WorkItemError::NotFound),
        Some(t) if t.built_in => Err(invalid(format!(
            "{} comes with Ingenious and stays",
            t.name
        ))),
        Some(_) => {
            store::delete_type(pool, key).await?;
            Ok(())
        }
    }
}

fn clean_options(kind: WorkPropertyKind, options: &[String]) -> Result<Vec<String>, WorkItemError> {
    let mut kept: Vec<String> = Vec::new();
    for option in options {
        let option = option.trim();
        if option.is_empty() {
            continue;
        }
        if option.chars().count() > MAX_OPTION {
            return Err(invalid(format!(
                "an option is {MAX_OPTION} characters at most"
            )));
        }
        if !kept.iter().any(|k| k.eq_ignore_ascii_case(option)) {
            kept.push(option.to_owned());
        }
    }
    match kind {
        WorkPropertyKind::Select if kept.is_empty() => {
            Err(invalid("a select property needs an option"))
        }
        WorkPropertyKind::Select if kept.len() > MAX_OPTIONS => Err(invalid(format!(
            "a select property takes {MAX_OPTIONS} options at most"
        ))),
        WorkPropertyKind::Select => Ok(kept),
        _ => Ok(Vec::new()),
    }
}

/// Adds a property to the type `key`, after its others.
pub async fn add_property(
    pool: &SqlitePool,
    key: &str,
    request: CreateWorkPropertyRequest,
    now: i64,
) -> Result<WorkItemProperty, WorkItemError> {
    let kind_of = get(pool, key).await?;
    let name = clean_name(&request.name, "a property")?;
    if kind_of
        .properties
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(&name))
    {
        return Err(invalid(format!(
            "{} already has a property called {name}",
            kind_of.name
        )));
    }
    if kind_of.properties.len() >= MAX_PROPERTIES {
        return Err(invalid(format!(
            "a type carries {MAX_PROPERTIES} properties at most"
        )));
    }
    let options = clean_options(request.kind, &request.options)?;
    let row = store::insert_property(
        pool,
        PropertyRow {
            id: new_id()?,
            item_type: key.to_owned(),
            name,
            kind: request.kind.as_str().to_owned(),
            options: serde_json::to_string(&options).unwrap_or_else(|_| "[]".into()),
            position: 0,
            created_at: now,
        },
    )
    .await?;
    Ok(property(row))
}

/// Removes the property `id` and every item's value for it.
pub async fn delete_property(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete_property(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

/// `value` as `property` stores it: trimmed, a number written plainly, a
/// date as `YYYY-MM-DD`, a select option as the option is spelt and a
/// checkbox as `true` or `false`. Empty text is no value.
pub fn clean_value(
    property: &WorkItemProperty,
    value: Option<&str>,
) -> Result<Option<String>, WorkItemError> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let name = &property.name;
    let clean = match property.kind {
        WorkPropertyKind::Text => {
            if value.chars().count() > MAX_TEXT {
                return Err(invalid(format!("{name} is {MAX_TEXT} characters at most")));
            }
            value.to_owned()
        }
        WorkPropertyKind::Number => match value.parse::<f64>() {
            Ok(n) if n.is_finite() => n.to_string(),
            _ => return Err(invalid(format!("{name} is a number"))),
        },
        WorkPropertyKind::Date => clean_date(Some(value.to_owned()))?.unwrap_or_default(),
        WorkPropertyKind::Select => property
            .options
            .iter()
            .find(|o| o.eq_ignore_ascii_case(value))
            .cloned()
            .ok_or_else(|| invalid(format!("{value} is not one of {name}'s options")))?,
        WorkPropertyKind::Checkbox => match value.to_ascii_lowercase().as_str() {
            "true" => "true".to_owned(),
            "false" => "false".to_owned(),
            _ => return Err(invalid(format!("{name} is true or false"))),
        },
    };
    Ok(Some(clean))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(kind: WorkPropertyKind, options: &[&str]) -> WorkItemProperty {
        WorkItemProperty {
            id: "p".into(),
            item_type: "bug".into(),
            name: "Field".into(),
            kind,
            options: options.iter().map(|o| o.to_string()).collect(),
            position: 0,
        }
    }

    #[test]
    fn values_are_checked_and_written_one_way() {
        use WorkPropertyKind::*;
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(
            clean_value(&prop(Text, &[]), Some("  hi ")).unwrap(),
            some("hi")
        );
        assert_eq!(
            clean_value(&prop(Number, &[]), Some("2.50")).unwrap(),
            some("2.5")
        );
        assert!(clean_value(&prop(Number, &[]), Some("lots")).is_err());
        assert_eq!(
            clean_value(&prop(Date, &[]), Some("2027-01-31")).unwrap(),
            some("2027-01-31")
        );
        assert!(clean_value(&prop(Date, &[]), Some("31/01/2027")).is_err());
        let sev = prop(Select, &["Low", "High"]);
        assert_eq!(clean_value(&sev, Some("high")).unwrap(), some("High"));
        assert!(clean_value(&sev, Some("Medium")).is_err());
        assert_eq!(
            clean_value(&prop(Checkbox, &[]), Some("TRUE")).unwrap(),
            some("true")
        );
        assert!(clean_value(&prop(Checkbox, &[]), Some("yes")).is_err());
        assert_eq!(clean_value(&prop(Text, &[]), Some("   ")).unwrap(), None);
        assert_eq!(clean_value(&prop(Number, &[]), None).unwrap(), None);
    }

    #[test]
    fn keys_come_from_names() {
        assert_eq!(type_key("User Story"), "user-story");
        assert_eq!(type_key("  Épica / 2 "), "épica-2");
        assert_eq!(type_key("!!"), "");
    }

    #[tokio::test]
    async fn types_and_properties_are_defined_and_removed() {
        let pool = db::connect(":memory:").await.unwrap();
        let story = create(
            &pool,
            CreateWorkItemTypeRequest {
                name: "User story".into(),
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!((story.key.as_str(), story.built_in), ("user-story", false));
        assert!(create(
            &pool,
            CreateWorkItemTypeRequest {
                name: "user STORY".into()
            },
            1
        )
        .await
        .is_err());

        let request = |name: &str, kind, options: &[&str]| CreateWorkPropertyRequest {
            name: name.into(),
            kind,
            options: options.iter().map(|o| o.to_string()).collect(),
        };
        let size = add_property(
            &pool,
            "user-story",
            request("Size", WorkPropertyKind::Select, &["S", " M ", "s", ""]),
            2,
        )
        .await
        .unwrap();
        assert_eq!(size.options, ["S", "M"]);
        assert!(add_property(
            &pool,
            "user-story",
            request("size", WorkPropertyKind::Text, &[]),
            2
        )
        .await
        .is_err());
        assert!(add_property(
            &pool,
            "user-story",
            request("Pick", WorkPropertyKind::Select, &[]),
            2
        )
        .await
        .is_err());
        let notes = add_property(
            &pool,
            "user-story",
            request("Notes", WorkPropertyKind::Text, &["x"]),
            2,
        )
        .await
        .unwrap();
        assert!(notes.options.is_empty());
        assert_eq!(notes.position, 1);

        assert_eq!(get(&pool, "user-story").await.unwrap().properties.len(), 2);
        delete_property(&pool, &notes.id).await.unwrap();
        assert!(matches!(
            delete_property(&pool, &notes.id).await,
            Err(WorkItemError::NotFound)
        ));
        assert!(delete(&pool, "task").await.is_err());
        delete(&pool, "user-story").await.unwrap();
        assert_eq!(list(&pool).await.unwrap().len(), 3);
    }
}
