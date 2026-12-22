//! Quote and photo packs. Installed ones replace the API's quotes and photos.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anstream::println;
use anyhow::{Context, Result, bail, ensure};
use clap::Subcommand;
use inquire::{Confirm, MultiSelect, Select, Text, required, validator::Validation};
use owo_colors::OwoColorize;
use serde_json::{Value, json};

use crate::{
    Mue, api,
    api::{load, text},
    brand, greeting,
};

#[derive(Subcommand)]
pub enum Cmd {
    /// Find packs by name, author or keyword
    Search { query: String },
    /// Choose which packs to use from a list
    Manage,
    /// Use a pack for quotes or photos
    Add {
        /// A name from the marketplace, or your own .json file
        pack: String,
    },
    /// Stop using a pack
    Remove { pack: String },
    /// Make your own pack
    Create,
    /// Check that a pack is ready to submit
    Check { file: PathBuf },
}

pub fn run(mue: &Mue, command: Option<Cmd>) -> Result<()> {
    fs::create_dir_all(mue.dir.join("packs"))?;
    match command {
        None => list(mue, ""),
        Some(Cmd::Search { query }) => list(mue, &query.to_lowercase()),
        Some(Cmd::Manage) => manage(mue),
        Some(Cmd::Add { pack }) => {
            if Path::new(&pack).is_file() {
                add_file(mue, Path::new(&pack))?;
            } else {
                add(mue, &pack)?;
            }
            greeting::refresh(mue)
        }
        Some(Cmd::Remove { pack }) => {
            ensure!(added(mue).contains(&pack), "`{pack}` isn't added");
            remove(mue, &pack)?;
            greeting::refresh(mue)
        }
        Some(Cmd::Create) => create(mue),
        Some(Cmd::Check { file }) => {
            check(&file)?;
            println!("{} is ready to submit", file.display().style(brand()));
            Ok(())
        }
    }
}

/// Settings and packs that need their own API only work in the extension.
fn available() -> Result<Vec<Value>> {
    let mut items = api::get("marketplace/items/all", &[])?;
    let Value::Array(mut items) = items["data"].take() else { bail!("no packs found") };
    items.retain(|item| item["type"] != "preset_settings" && item["item_count"].as_u64() > Some(0));
    Ok(items)
}

fn pack_path(mue: &Mue, name: &str) -> PathBuf {
    mue.dir.join("packs").join(format!("{name}.json"))
}

fn added(mue: &Mue) -> Vec<String> {
    let files = fs::read_dir(mue.dir.join("packs")).into_iter().flatten().flatten();
    files.filter_map(|file| Some(file.path().file_stem()?.to_str()?.to_owned())).collect()
}

fn list(mue: &Mue, query: &str) -> Result<()> {
    let (items, added) = (available()?, added(mue));
    for (kind, title) in [("quote_packs", "Quote packs"), ("photo_packs", "Photo packs")] {
        let mut items = items
            .iter()
            .filter(|item| {
                let fields = [&item["display_name"], &item["author"], &item["keywords"]];
                fields.iter().any(|field| field.to_string().to_lowercase().contains(query))
            })
            .filter(|item| item["type"] == kind)
            .peekable();
        if items.peek().is_some() {
            println!("\n{}", title.style(brand()));
        }
        for item in items {
            let name = text(item, "/name").unwrap_or_default();
            let tick = if added.iter().any(|added| added == name) { "✓" } else { " " };
            let author = text(item, "/author").unwrap_or("Unknown");
            let details = format!("{} by {author}", item["item_count"]);
            println!("{} {name:<34} {}", tick.style(brand()), details.dimmed());
        }
    }
    println!();
    mue.hint("Choose which to use with `mue marketplace manage`");
    Ok(())
}

fn manage(mue: &Mue) -> Result<()> {
    let before = added(mue);
    // Your own packs aren't in the marketplace, so added ones go first.
    let mut names = before.clone();
    for item in available()? {
        let name = text(&item, "/name").unwrap_or_default().to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let ticked: Vec<usize> = (0..before.len()).collect();
    let after = MultiSelect::new("Packs to use", names)
        .with_default(&ticked)
        .with_page_size(15)
        .prompt()?;
    for name in before.iter().filter(|name| !after.contains(name)) {
        remove(mue, name)?;
    }
    for name in after.iter().filter(|name| !before.contains(name)) {
        add(mue, name)?;
    }
    greeting::refresh(mue)
}

fn add(mue: &Mue, name: &str) -> Result<()> {
    let items = available()?;
    let item = items.iter().find(|item| item["name"] == name);
    let path = item.and_then(|item| text(item, "/canonical_path"));
    let path = path.with_context(|| format!("no pack called `{name}`"))?;
    let data = api::get(&format!("marketplace/item/{path}"), &[])?["data"].take();
    fs::write(pack_path(mue, name), data.to_string())?;
    println!("Added {}", name.style(brand()));
    Ok(())
}

fn add_file(mue: &Mue, file: &Path) -> Result<()> {
    check(file)?;
    let name = file.file_stem().and_then(|name| name.to_str()).context("file has no name")?;
    fs::copy(file, pack_path(mue, name))?;
    println!("Added {}", name.style(brand()));
    Ok(())
}

fn remove(mue: &Mue, name: &str) -> Result<()> {
    fs::remove_file(pack_path(mue, name))?;
    println!("Removed {}", name.style(brand()));
    Ok(())
}

fn is_url(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

/// The same rules as the marketplace repository's tests.
fn check(file: &Path) -> Result<()> {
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

fn create(mue: &Mue) -> Result<()> {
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
    let result = |pack: Value| {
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
