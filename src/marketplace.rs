//! Quote and photo packs. Installed ones replace the API's quotes and photos.

mod creator;

use std::{
    fs,
    path::{Path, PathBuf},
};

use anstream::println;
use anyhow::{Context, Result, bail, ensure};
use clap::Subcommand;
use inquire::MultiSelect;
use owo_colors::OwoColorize;
use serde_json::Value;

use crate::{
    api::{self, text},
    brand,
    config::Mue,
    greeting,
};
use creator::{check, create};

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
