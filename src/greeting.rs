//! The new tab page, in the terminal.

use std::{
    env, fs,
    io::IsTerminal,
    process::{Command, Stdio},
    time::Duration,
};

use anstream::{print, println};
use anyhow::Result;
use chrono::{Local, Timelike};
use image::imageops::FilterType;
use owo_colors::OwoColorize;
use serde_json::{Value, json};

use crate::{
    api::{self, text},
    brand,
    config::Mue,
};

/// The photo's size in characters, which are usually twice as tall as they are wide.
const PHOTO: (u32, u32) = (40, 11);

/// Saves what the next greeting shows, so that it is instant. Being offline leaves gaps.
pub fn refresh(mue: &Mue) -> Result<()> {
    let photo = mue.photo(None, "datasaver").and_then(|photo| {
        let thumbnail =
            api::download(&photo)?.resize_to_fill(PHOTO.0 * 20, PHOTO.1 * 40, FilterType::Triangle);
        thumbnail.save(mue.dir.join("next.jpg"))?;
        Ok(photo)
    });
    let next = json!({
        "photo": photo.ok(),
        "quote": mue.quote(None).ok(),
        "weather": mue.option("city").and_then(|city| api::weather(city).ok()),
    });
    fs::write(mue.dir.join("next.json"), next.to_string())?;
    Ok(())
}

pub fn show(mue: &Mue) -> Result<()> {
    let path = mue.dir.join("next.json");
    if !path.exists() {
        refresh(mue)?;
    }
    let mut next = api::load(&path).unwrap_or_default();
    // The last terminal may have been opened a while ago.
    let age = fs::metadata(&path)?.modified()?.elapsed().unwrap_or_default();
    if let Some(city) = mue.option("city").filter(|_| age > Duration::from_secs(60 * 60)) {
        next["weather"] = api::weather(city).unwrap_or_default();
    }
    if mue.option("quote") == Some("off") {
        next["quote"] = Value::Null;
    }

    let now = Local::now();
    let greeting = match now.hour() {
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    };
    let account = whoami::realname().or_else(|_| whoami::username()).unwrap_or_default();
    let name = mue.option("name").or(account.split_whitespace().next());
    let greeting = greeting.to_string() + &name.map(|name| format!(", {name}")).unwrap_or_default();
    let clock = if mue.option("clock") == Some("12") { "%-I:%M %p" } else { "%H:%M" };

    // Windows terminals have true colour, but don't say so.
    let windows = cfg!(windows) || env::var_os("WT_SESSION").is_some();
    let colour = supports_color::on(supports_color::Stream::Stdout);
    let truecolor = colour.is_some_and(|colour| colour.has_16m || windows);
    let columns = viuer::terminal_size().0 as usize;
    let photo = image::open(mue.dir.join("next.jpg")).ok().filter(|_| {
        truecolor
            && std::io::stdout().is_terminal()
            && columns >= PHOTO.0 as usize + 35
            && mue.option("photo") != Some("off")
    });
    let indent = if photo.is_some() { PHOTO.0 as usize + 5 } else { 2 };

    let mut lines = vec![
        greeting.style(brand()).to_string(),
        format!("{}  {}", now.format(clock).bold(), now.format("%A %-d %B").dimmed()),
    ];
    if let Some(quote) = text(&next, "/quote/quote") {
        lines.push(String::new());
        let quote = format!("“{quote}”");
        let mut quote = textwrap::wrap(&quote, columns.saturating_sub(indent + 2).clamp(20, 56));
        if quote.len() > 4 {
            quote.truncate(4);
            *quote[3].to_mut() += "…";
        }
        lines.extend(quote.iter().map(|line| line.to_string()));
        lines.extend(text(&next, "/quote/author").map(|author| author.dimmed().to_string()));
    }
    lines.push(String::new());
    if next["weather"].is_object() {
        lines.push(mue.weather_line(&next["weather"]));
    }
    if photo.is_some() {
        let by = text(&next, "/photo/photographer").map(|name| format!("Photo by {name}"));
        let place = text(&next, "/photo/location/name").map(str::to_owned);
        let credit = by.into_iter().chain(place).collect::<Vec<_>>().join(", ");
        lines.push(credit.dimmed().to_string());
        // Centred next to the photo.
        let space = (PHOTO.1 as usize).saturating_sub(lines.len());
        lines.splice(0..0, vec![String::new(); space / 2]);
        lines.resize(lines.len().max(PHOTO.1 as usize), String::new());
    }

    println!();
    for line in &lines {
        println!("{:indent$}{line}", "");
    }
    println!();
    if let Some(photo) = photo {
        // The text went first, so that the photo can't scroll the terminal.
        let up = lines.len() + 1;
        print!("\x1b[{up}A");
        let config = viuer::Config {
            absolute_offset: false,
            x: 2,
            width: Some(PHOTO.0),
            height: Some(PHOTO.1),
            restore_cursor: true,
            truecolor,
            ..Default::default()
        };
        viuer::print(&photo, &config)?;
        print!("\x1b[{up}B\r");
    }
    if !mue.dir.join("config.json").exists() {
        mue.hint("Add the weather with `mue config --city London`");
    }

    Command::new(env::current_exe()?)
        .arg("refresh")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}
