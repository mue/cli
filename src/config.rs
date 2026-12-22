use std::{fs, path::PathBuf};

use anstream::println;
use anyhow::{Context, Result};
use clap::Args;
use owo_colors::OwoColorize;
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    api::{self, load},
    brand, greeting,
};

pub const QUALITIES: [&str; 4] = ["original", "high", "normal", "datasaver"];

#[derive(Args, Serialize)]
pub struct Config {
    #[arg(long, help = "What to call you")]
    name: Option<String>,
    #[arg(long, help = "Where to show the weather for")]
    city: Option<String>,
    #[arg(long, value_parser = ["metric", "imperial"], help = "Temperature and wind units")]
    units: Option<String>,
    #[arg(long, value_parser = ["12", "24"], help = "12 or 24-hour clock")]
    clock: Option<String>,
    #[arg(long, help = "Quote language, such as en or fr")]
    lang: Option<String>,
    #[arg(long, help = "Photo category, such as landscapes")]
    category: Option<String>,
    #[arg(long, value_parser = QUALITIES, help = "Wallpaper quality")]
    quality: Option<String>,
    #[arg(long, value_parser = ["on", "off"], help = "Show a photo in the greeting")]
    photo: Option<String>,
    #[arg(long, value_parser = ["on", "off"], help = "Show a quote in the greeting")]
    quote: Option<String>,
    #[arg(long, value_parser = ["on", "off"], help = "Show tips on what to try next")]
    hints: Option<String>,
}

pub struct Mue {
    pub dir: PathBuf,
    pub config: Value,
}

impl Mue {
    pub fn load() -> Result<Self> {
        let dir = dirs::data_local_dir().context("no data folder")?.join("com.muetab.cli");
        fs::create_dir_all(&dir)?;

        let config = load(&dir.join("config.json")).unwrap_or_else(|| json!({}));
        Ok(Self { dir, config })
    }

    pub fn option(&self, name: &str) -> Option<&str> {
        self.config[name].as_str().filter(|value| !value.is_empty())
    }

    pub fn hint(&self, hint: &str) {
        if self.option("hints") != Some("off") {
            println!("{}", hint.dimmed());
        }
    }

    pub fn configure(&mut self, changes: Config) -> Result<()> {
        let given = |option: &Option<String>| option.clone().filter(|value| !value.is_empty());
        if let Some(city) = given(&changes.city) {
            api::weather(&city)?;
        }

        if let Some(category) = given(&changes.category) {
            self.photo(Some(&category), "datasaver")?;
        }

        if let Some(lang) = given(&changes.lang) {
            self.quote(Some(&lang))?;
        }

        let mut changed = false;
        for (name, value) in serde_json::to_value(changes)?.as_object().into_iter().flatten() {
            if !value.is_null() {
                self.config[name] = value.clone();
                changed = true;
            }

            let value = self.option(name).unwrap_or("-");
            println!("{} {value}", format!("{name:<9}").style(brand()));
        }

        if changed {
            fs::write(self.dir.join("config.json"), self.config.to_string())?;
            greeting::refresh(self)?;
        }
        Ok(())
    }
}
