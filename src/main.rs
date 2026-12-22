mod api;
mod greeting;
mod marketplace;
mod wallpaper;

use std::{fs, path::PathBuf};

use anstream::println;
use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use owo_colors::{OwoColorize, Style};
use serde::Serialize;
use serde_json::{Value, json};

use api::{format_quote, load, text};

/// Mue for the command line. Run without a command for a new tab in your terminal.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Set the wallpaper to a random Mue photo, or to your own file
    #[command(args_conflicts_with_subcommands = true)]
    Wallpaper {
        #[command(subcommand)]
        action: Option<WallpaperCmd>,
        file: Option<PathBuf>,
        /// Such as landscapes, architecture, plants or animals
        #[arg(long, conflicts_with = "file")]
        category: Option<String>,
        #[arg(long, value_parser = QUALITIES)]
        quality: Option<String>,
    },
    /// Show details of the last photo set with `mue wallpaper`
    Info {
        #[arg(long)]
        json: bool,
    },
    /// Print a random quote
    Quote {
        /// Language code, such as en or fr. Skips quote packs
        #[arg(long)]
        lang: Option<String>,
        /// Copy it to the clipboard too
        #[arg(long)]
        copy: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show the weather
    Weather {
        /// Defaults to the city in `mue config`
        city: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Browse and add quote and photo packs
    Marketplace {
        #[command(subcommand)]
        action: Option<marketplace::Cmd>,
    },
    /// Show or change options. Use "" to clear one
    Config(Config),
    /// Gets the next greeting ready in the background
    #[command(hide = true)]
    Refresh,
}

#[derive(Subcommand)]
enum WallpaperCmd {
    /// Go back to the wallpaper before
    Undo,
    /// Save the current wallpaper to your pictures
    Save,
}

const QUALITIES: [&str; 4] = ["original", "high", "normal", "datasaver"];

#[derive(Args, Serialize)]
struct Config {
    /// What to call you
    #[arg(long)]
    name: Option<String>,
    /// Where to show the weather for
    #[arg(long)]
    city: Option<String>,
    #[arg(long, value_parser = ["metric", "imperial"])]
    units: Option<String>,
    #[arg(long, value_parser = ["12", "24"])]
    clock: Option<String>,
    /// Quote language, such as en or fr
    #[arg(long)]
    lang: Option<String>,
    /// Photo category, such as landscapes
    #[arg(long)]
    category: Option<String>,
    /// Wallpaper quality
    #[arg(long, value_parser = QUALITIES)]
    quality: Option<String>,
    /// Show a photo in the greeting
    #[arg(long, value_parser = ["on", "off"])]
    photo: Option<String>,
    /// Show a quote in the greeting
    #[arg(long, value_parser = ["on", "off"])]
    quote: Option<String>,
    /// Show tips on what to try next
    #[arg(long, value_parser = ["on", "off"])]
    hints: Option<String>,
}

/// The data folder and the options saved in it.
struct Mue {
    dir: PathBuf,
    config: Value,
}

impl Mue {
    fn option(&self, name: &str) -> Option<&str> {
        self.config[name].as_str().filter(|value| !value.is_empty())
    }

    fn hint(&self, hint: &str) {
        if self.option("hints") != Some("off") {
            println!("{}", hint.dimmed());
        }
    }
}

/// Mue's orange.
fn brand() -> Style {
    Style::new().truecolor(0xff, 0x7a, 0x4d).bold()
}

fn main() -> Result<()> {
    let dir = dirs::data_local_dir().context("no data folder")?.join("com.muetab.cli");
    fs::create_dir_all(&dir)?;
    let config = load(&dir.join("config.json")).unwrap_or_else(|| json!({}));
    let mut mue = Mue { dir, config };

    match Cli::parse().command {
        None => greeting::show(&mue)?,
        Some(Cmd::Refresh) => greeting::refresh(&mue)?,
        Some(Cmd::Wallpaper { action: Some(WallpaperCmd::Undo), .. }) => wallpaper::undo(&mue)?,
        Some(Cmd::Wallpaper { action: Some(WallpaperCmd::Save), .. }) => wallpaper::save()?,
        Some(Cmd::Wallpaper { file: Some(file), .. }) => wallpaper::set_file(&mue, &file)?,
        Some(Cmd::Wallpaper { category, quality, .. }) => {
            let quality = quality.as_deref().or(mue.option("quality")).unwrap_or("high");
            let photo = mue.photo(category.as_deref(), quality)?;
            wallpaper::set_photo(&mue, &photo)?;
            print_photo(&photo);
        }
        Some(Cmd::Info { json }) => {
            let photo =
                wallpaper::details(&mue).context("no Mue photo set, try `mue wallpaper`")?;
            if json {
                println!("{photo}");
            } else {
                print_photo(&photo);
            }
        }
        Some(Cmd::Quote { lang, copy, json }) => {
            let quote = mue.quote(lang.as_deref())?;
            let formatted = format_quote(&quote);
            println!("{}", if json { quote.to_string() } else { formatted.clone() });
            if copy {
                arboard::Clipboard::new()?.set_text(formatted)?;
            }
        }
        Some(Cmd::Weather { city, json }) => {
            let city = city.as_deref().or(mue.option("city"));
            let weather = api::weather(city.context("which city? Try `mue weather London`")?)?;
            if json {
                println!("{weather}");
            } else {
                mue.print_weather(&weather);
            }
        }
        Some(Cmd::Marketplace { action }) => marketplace::run(&mue, action)?,
        Some(Cmd::Config(changes)) => configure(&mut mue, changes)?,
    }
    Ok(())
}

fn configure(mue: &mut Mue, changes: Config) -> Result<()> {
    // Check these now, because the greeting leaves out anything it can't get.
    let given = |option: &Option<String>| option.clone().filter(|value| !value.is_empty());
    if let Some(city) = given(&changes.city) {
        api::weather(&city)?;
    }
    if let Some(category) = given(&changes.category) {
        mue.photo(Some(&category), "datasaver")?;
    }
    if let Some(lang) = given(&changes.lang) {
        mue.quote(Some(&lang))?;
    }
    let mut changed = false;
    for (name, value) in serde_json::to_value(changes)?.as_object().into_iter().flatten() {
        if !value.is_null() {
            mue.config[name] = value.clone();
            changed = true;
        }
        let value = mue.option(name).unwrap_or("-");
        println!("{} {value}", format!("{name:<9}").style(brand()));
    }
    if changed {
        fs::write(mue.dir.join("config.json"), mue.config.to_string())?;
        greeting::refresh(mue)?;
    }
    Ok(())
}

fn print_photo(photo: &Value) {
    let location = text(photo, "/location/name").unwrap_or("Unknown location");
    let photographer = text(photo, "/photographer").unwrap_or("Unknown");
    println!("{} by {photographer}", location.style(brand()));
    if let Some(camera) = text(photo, "/camera") {
        println!("{}", camera.dimmed());
    }
    if let Some(id) = text(photo, "/id") {
        println!("{}", format!("https://mue.photos/p/{id}").dimmed());
    }
}
