//! Makes and checks packs.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anstream::println;
use anyhow::{Context, Result, ensure};
use inquire::{Confirm, Select, Text, required, validator::Validation};
use owo_colors::OwoColorize;
use serde_json::json;

use super::add_file;
use crate::{
    api::{load, text},
    brand,
    config::Mue,
    greeting,
};

fn is_url(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

/// The same rules as the marketplace repository's tests.
pub fn check(file: &Path) -> Result<()> {
    let pack = load(file).with_context(|| format!("{} is not a JSON file", file.display()))?;
    let photos = pack["photos"].as_array();
    let mut required = vec!["name", "description", "author"];
    if photos.is_some() {
        required.push("icon_url");
    }
    for field in required {
        ensure!(
            pack[field].as_str().is_some_and(|value| !value.is_empty()),
            "`{field}` is missing"
        );
    }
    let items =
        photos.or(pack["quotes"].as_array()).context("there are no `quotes` or `photos`")?;
    ensure!(!items.is_empty(), "the pack is empty");
    for (index, item) in items.iter().enumerate() {
        let valid = match photos {
            Some(_) => text(item, "/url/default").is_some_and(is_url),
            None => text(item, "/quote").is_some(),
        };
        let kind = if photos.is_some() { "photo has no valid link" } else { "quote has no text" };
        ensure!(valid, "number {}: {kind}", index + 1);
    }
    ensure!(
        photos.is_none() || text(&pack, "/icon_url").is_some_and(is_url),
        "`icon_url` is not a link"
    );
    Ok(())
}

pub fn create(mue: &Mue) -> Result<()> {
    let ask = |question| Text::new(question).with_validator(required!()).prompt();
    let link = |input: &str| {
        Ok(if input.is_empty() || is_url(input) {
            Validation::Valid
        } else {
            Validation::Invalid("Links start with https://".into())
        })
    };

    let photos =
        Select::new("What's in your pack?", vec!["Quotes", "Photos"]).prompt()? == "Photos";
    let name = ask("Name")?;
    let file = name.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "_");
    let file = PathBuf::from(format!("{file}.json"));
    ensure!(!file.exists(), "{} already exists", file.display());
    let mut pack =
        json!({ "name": name, "description": ask("Description")?, "author": ask("Your name")? });
    if photos {
        let icon = Text::new("Icon link").with_help_message("A square image");
        pack["icon_url"] = icon.with_validator(required!()).with_validator(link).prompt()?.into();
    }

    let mut items = Vec::new();
    loop {
        let question =
            format!("{} {}", if photos { "Photo link" } else { "Quote" }, items.len() + 1);
        let item = Text::new(&question).with_help_message("Leave empty to finish");
        let item = if photos { item.with_validator(link) } else { item };
        // Pressing escape finishes too, so that nothing is lost.
        let Some(item) = item.prompt_skippable()?.filter(|item| !item.trim().is_empty()) else {
            break;
        };
        let optional =
            |question| Text::new(question).prompt_skippable().map(Option::unwrap_or_default);
        items.push(if photos {
            json!({
                "photographer": optional("Photographer")?,
                "location": optional("Location")?,
                "url": { "default": item },
            })
        } else {
            json!({ "quote": item, "author": optional("Who said it?")? })
        });
    }
    ensure!(!items.is_empty(), "the pack is empty, so it wasn't saved");
    pack[if photos { "photos" } else { "quotes" }] = items.into();
    fs::write(&file, serde_json::to_string_pretty(&pack)? + "\n")?;
    check(&file)?;
    println!("\nSaved {}", file.display().style(brand()));

    if Confirm::new("Use it now?").with_default(true).prompt()? {
        add_file(mue, &file)?;
        greeting::refresh(mue)?;
    }
    let folder = if photos { "photo_packs" } else { "quote_packs" };
    println!("To share it, add it to data/{folder} at https://github.com/mue/marketplace");
    Ok(())
}

#[test]
fn checks_packs() {
    let file = std::env::temp_dir().join(format!("mue-pack-{}.json", std::process::id()));
    let result = |pack: serde_json::Value| {
        fs::write(&file, pack.to_string()).unwrap();
        check(&file).map_err(|error| error.to_string())
    };
    let quotes =
        json!({ "name": "A", "description": "B", "author": "C", "quotes": [{ "quote": "D" }] });
    assert_eq!(result(quotes.clone()), Ok(()));
    let mut empty = quotes.clone();
    empty["quotes"] = json!([]);
    assert_eq!(result(empty), Err("the pack is empty".into()));
    let mut photos = quotes;
    photos["photos"] = json!([{ "url": { "default": "photo.jpg" } }]);
    assert_eq!(result(photos.clone()), Err("`icon_url` is missing".into()));
    photos["icon_url"] = "https://example.com/icon.png".into();
    assert_eq!(result(photos), Err("number 1: photo has no valid link".into()));
    fs::remove_file(file).unwrap();
}
