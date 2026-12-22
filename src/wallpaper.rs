//! Sets the wallpaper, keeping copies of the last few to go back to.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anstream::println;
use anyhow::{Context, Result, anyhow, ensure};
use serde_json::Value;

use crate::{
    api::{download, load, text},
    config::Mue,
};

const HISTORY: usize = 10;

/// Copies of past wallpapers, oldest first. Photos have a .json next to them.
fn history(mue: &Mue) -> Vec<PathBuf> {
    let files = fs::read_dir(mue.dir.join("wallpapers")).into_iter().flatten().flatten();
    let mut files: Vec<_> = files.map(|file| file.path()).collect();
    files.retain(|file| file.extension().is_none_or(|extension| extension != "json"));
    files.sort();
    files
}

fn current() -> Option<PathBuf> {
    fs::canonicalize(wallpaper::get().ok()?).ok()
}

fn is_current(path: &Path) -> bool {
    current().is_some_and(|current| fs::canonicalize(path).is_ok_and(|path| path == current))
}

/// Where to put the next wallpaper. Names are times, so that they sort by age.
fn next_path(mue: &Mue, extension: &str) -> Result<PathBuf> {
    let dir = mue.dir.join("wallpapers");
    fs::create_dir_all(&dir)?;
    let time = chrono::Utc::now().format("%Y%m%d%H%M%S%6f");
    Ok(dir.join(format!("{time}.{extension}")))
}

fn copy(mue: &Mue, file: &Path) -> Result<PathBuf> {
    let extension = file.extension().and_then(|extension| extension.to_str()).unwrap_or("jpg");
    let path = next_path(mue, extension)?;
    fs::copy(file, &path)?;
    Ok(path)
}

/// Keeps a wallpaper that was set by something else, so that undo can go back to it.
fn keep_current(mue: &Mue) -> Result<()> {
    if let Some(current) = current()
        && !history(mue).last().is_some_and(|last| is_current(last))
    {
        copy(mue, &current)?;
    }
    Ok(())
}

pub fn set_file(mue: &Mue, file: &Path) -> Result<()> {
    ensure!(file.is_file(), "{} is not a file", file.display());
    keep_current(mue)?;
    set_new(mue, &copy(mue, file)?)
}

/// Saves a photo as a JPEG, because not every desktop can use WebP wallpapers.
pub fn set_photo(mue: &Mue, photo: &Value) -> Result<()> {
    let image = download(photo)?;
    keep_current(mue)?;
    let path = next_path(mue, "jpg")?;
    image.save(&path)?;
    fs::write(path.with_extension("json"), photo.to_string())?;
    set_new(mue, &path)
}

fn set_new(mue: &Mue, path: &Path) -> Result<()> {
    if let Err(error) = set(path) {
        remove(path)?;
        return Err(error);
    }
    let history = history(mue);
    history.iter().rev().skip(HISTORY).try_for_each(|old| remove(old))
}

fn set(path: &Path) -> Result<()> {
    let path = path.to_str().context("path is not valid UTF-8")?;
    wallpaper::set_from_path(path).map_err(|error| anyhow!("{error}"))?;
    // GNOME has a separate wallpaper for dark mode, which the crate doesn't set.
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("gsettings")
        .args([
            "set",
            "org.gnome.desktop.background",
            "picture-uri-dark",
            &format!("file://{path}"),
        ])
        .stderr(std::process::Stdio::null())
        .status();
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
    fs::remove_file(path)?;
    let _ = fs::remove_file(path.with_extension("json"));
    Ok(())
}

pub fn undo(mue: &Mue) -> Result<()> {
    let mut history = history(mue);
    // If something else has changed the wallpaper since, the last one is what to go back to.
    let undone = if current().is_none() || history.last().is_some_and(|last| is_current(last)) {
        history.pop()
    } else {
        None
    };
    set(history.last().context("nothing to go back to")?)?;
    undone.map_or(Ok(()), |undone| remove(&undone))
}

/// Details of the last photo, if it came from Mue.
pub fn details(mue: &Mue) -> Option<Value> {
    load(&history(mue).last()?.with_extension("json"))
}

pub fn save() -> Result<()> {
    let current = current().context("couldn't find the current wallpaper")?;
    let details = load(&current.with_extension("json"));
    let name =
        details.as_ref().and_then(|photo| text(photo, "/location/name")).unwrap_or("Wallpaper");
    let name = name.replace(|c: char| !c.is_alphanumeric() && !" ,-".contains(c), "");
    let time = chrono::Local::now().format("%Y-%m-%d %H%M%S");
    let dir = dirs::picture_dir().context("no pictures folder")?.join("Mue");
    fs::create_dir_all(&dir)?;
    let extension = current.extension().unwrap_or_default().to_string_lossy();
    let path = dir.join(format!("{name} {time}.{extension}"));
    fs::copy(current, &path)?;
    println!("Saved to {}", path.display());
    Ok(())
}
