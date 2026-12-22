//! Quotes, photos and weather, from the Mue API or installed packs.

use std::{fs, path::Path, time::Duration};

use anstream::println;
use anyhow::{Context, Result, ensure};
use image::DynamicImage;
use owo_colors::OwoColorize;
use serde_json::{Value, json};

use crate::{brand, config::Mue};

pub fn get(path: &str, query: &[(&str, &str)]) -> Result<Value> {
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(5))).build().into();
    let url = format!("https://api.muetab.com/v2/{path}");
    let mut response = agent.get(url).query_pairs(query.iter().copied()).call()?;
    Ok(response.body_mut().read_json()?)
}

pub fn load(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Gets a text field, treating empty ones as missing.
pub fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer)?.as_str().map(str::trim).filter(|text| !text.is_empty())
}

pub fn format_quote(quote: &Value) -> String {
    let words = text(quote, "/quote").unwrap_or_default();
    let author = text(quote, "/author").map(|author| format!(" - {author}"));
    format!("\"{words}\"{}", author.unwrap_or_default())
}

pub fn weather(city: &str) -> Result<Value> {
    get("weather", &[("city", city)])
        .with_context(|| format!("couldn't get the weather for `{city}`"))
}

pub fn download(photo: &Value) -> Result<DynamicImage> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(10)))
        .build()
        .into();
    let url = text(photo, "/file").context("photo has no file")?;
    let bytes = agent.get(url).call()?.body_mut().with_config().limit(100 << 20).read_to_vec()?;
    Ok(image::load_from_memory(&bytes)?.into_rgb8().into())
}

impl Mue {
    /// A random quote. Installed packs are used unless there is a language.
    pub fn quote(&self, lang: Option<&str>) -> Result<Value> {
        if let (None, Some(quote)) = (lang, self.from_packs("quotes")) {
            return Ok(quote);
        }
        let lang = lang.or(self.option("lang")).unwrap_or("en");
        get("quotes/random", &[("language", lang)])
            .with_context(|| format!("couldn't get a quote in `{lang}`"))
    }

    /// A random photo's details. Installed packs are used unless there is a category.
    pub fn photo(&self, category: Option<&str>, quality: &str) -> Result<Value> {
        if let (None, Some(photo)) = (category, self.from_packs("photos")) {
            return Ok(json!({
                "file": photo["url"]["default"],
                "location": { "name": photo["location"] },
                "photographer": photo["photographer"],
            }));
        }
        let category = category.or(self.option("category")).unwrap_or_default();
        let photo = get("images/random", &[("quality", quality), ("categories", category)])?;
        // The API ignores categories it doesn't know.
        ensure!(
            category.is_empty() || photo["category"] == category,
            "no category called `{category}`"
        );
        Ok(photo)
    }

    fn from_packs(&self, kind: &str) -> Option<Value> {
        let packs = fs::read_dir(self.dir.join("packs")).ok()?.flatten();
        let packs = packs.filter_map(|pack| load(&pack.path()));
        let items: Vec<_> =
            packs.flat_map(|pack| pack[kind].as_array().cloned().unwrap_or_default()).collect();
        fastrand::choice(items)
    }

    /// The API's temperatures are in kelvin.
    fn temperature(&self, kelvin: &Value) -> String {
        let celsius = kelvin.as_f64().unwrap_or_default() - 273.15;
        let imperial = self.option("units") == Some("imperial");
        let degrees = if imperial { celsius * 1.8 + 32.0 } else { celsius };
        // Adding zero turns -0 into 0.
        format!("{}°{}", degrees.round() + 0.0, if imperial { "F" } else { "C" })
    }

    /// Such as "☁  5°C London".
    pub fn weather_line(&self, weather: &Value) -> String {
        let icon = match text(weather, "/weather/0/icon").unwrap_or_default() {
            "01n" => "☾",
            icon => match icon.get(..2) {
                Some("01") => "☀",
                Some("09" | "10") => "☂",
                Some("11") => "ϟ",
                Some("13") => "❄",
                Some("50") => "≋",
                _ => "☁",
            },
        };
        let temperature = self.temperature(&weather["main"]["temp"]);
        // Some terminals draw the icon twice as wide, so it needs two spaces.
        format!("{icon}  {temperature} {}", text(weather, "/name").unwrap_or_default())
    }

    pub fn print_weather(&self, weather: &Value) {
        let main = &weather["main"];
        println!("\n{}", self.weather_line(weather).style(brand()));
        println!(
            "  {}, feels like {}",
            text(weather, "/weather/0/description").unwrap_or("unknown"),
            self.temperature(&main["feels_like"])
        );
        let speed = weather["wind"]["speed"].as_f64().unwrap_or_default();
        let wind = match self.option("units") {
            Some("imperial") => format!("{:.0} mph", speed * 2.237),
            _ => format!("{:.0} km/h", speed * 3.6),
        };
        let details = format!(
            "  ↑ {}  ↓ {}  humidity {}%  wind {wind}",
            self.temperature(&main["temp_max"]),
            self.temperature(&main["temp_min"]),
            main["humidity"]
        );
        println!("{}\n", details.dimmed());
    }
}

#[test]
#[ignore = "uses the live Mue API"]
fn gets_photos_and_rejects_unknown_categories() {
    let mue = Mue { dir: "missing".into(), config: json!({}) };
    let photo = mue.photo(Some("animals"), "datasaver").unwrap();
    assert_eq!(photo["category"], "animals");
    assert!(download(&photo).unwrap().width() > 0);
    assert!(mue.photo(Some("nope"), "datasaver").is_err());
}

#[test]
fn converts_temperatures() {
    let mut mue = Mue { dir: "missing".into(), config: json!({}) };
    assert_eq!(mue.temperature(&json!(272.95)), "0°C");
    mue.config = json!({ "units": "imperial" });
    assert_eq!(mue.temperature(&json!(273.15)), "32°F");
}
