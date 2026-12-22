mod api;
mod config;
mod greeting;
mod marketplace;
mod wallpaper;

use std::path::PathBuf;

use anstream::println;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use owo_colors::{OwoColorize, Style};
use serde_json::Value;

use api::{format_quote, text};
use config::{Config, Mue, QUALITIES};

#[derive(Parser)]
#[command(
    version,
    about = "Mue for the command line. Run without a command for a new tab in your terminal"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    #[command(
        args_conflicts_with_subcommands = true,
        about = "Set the wallpaper to a random Mue photo, or to your own file"
    )]
    Wallpaper {
        #[command(subcommand)]
        action: Option<WallpaperCmd>,
        #[arg(help = "Your own image")]
        file: Option<PathBuf>,
        #[arg(
            long,
            conflicts_with = "file",
            help = "Such as landscapes, architecture, plants or animals"
        )]
        category: Option<String>,
        #[arg(long, value_parser = QUALITIES)]
        quality: Option<String>,
    },
    #[command(about = "Show details of the last photo set with `mue wallpaper`")]
    Info {
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Print a random quote")]
    Quote {
        #[arg(long, help = "Language code, such as en or fr. Skips quote packs")]
        lang: Option<String>,
        #[arg(long, help = "Copy it to the clipboard too")]
        copy: bool,
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Show the weather")]
    Weather {
        #[arg(help = "Defaults to the city in `mue config`")]
        city: Option<String>,
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Browse, add and make quote and photo packs")]
    Marketplace {
        #[command(subcommand)]
        action: Option<marketplace::Cmd>,
    },
    #[command(about = "Show or change options. Use \"\" to clear one")]
    Config(Config),
    #[command(hide = true)]
    Refresh,
}

#[derive(Subcommand)]
enum WallpaperCmd {
    #[command(about = "Go back to the wallpaper before")]
    Undo,
    #[command(about = "Save the current wallpaper to your pictures")]
    Save,
}

fn brand() -> Style {
    Style::new().truecolor(0xff, 0x7a, 0x4d).bold()
}

fn main() -> Result<()> {
    let mut mue = Mue::load()?;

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
        Some(Cmd::Config(changes)) => mue.configure(changes)?,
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
