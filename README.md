# MueCLI
Mue for the command line

## Installing
On macOS and Linux:

```
curl -LsSf https://github.com/mue/cli/releases/latest/download/mue-cli-installer.sh | sh
```

On Windows, in PowerShell:

```
irm https://github.com/mue/cli/releases/latest/download/mue-cli-installer.ps1 | iex
```

Run it again to update. You can also download it from the [releases page](https://github.com/mue/cli/releases), or run `cargo install --git https://github.com/mue/cli` if you have Rust.

## Using it

```
mue                                        # a new tab, in your terminal

mue wallpaper                              # random photo
mue wallpaper --category landscapes
mue wallpaper ./photo.jpg                  # your own file
mue wallpaper undo                         # go back to the one before
mue wallpaper save                         # keep it in your pictures
mue info                                   # details of the last Mue photo

mue quote --lang fr --copy
mue weather London

mue marketplace                            # browse quote and photo packs
mue marketplace search movie
mue marketplace add 100_movie_quotes
mue marketplace remove 100_movie_quotes
mue marketplace manage                     # tick the packs to use

mue marketplace create                     # make your own pack
mue marketplace check my_pack.json         # see if it's ready to submit
mue marketplace add my_pack.json           # try it out

mue config                                 # show your options
mue config --city London --units metric --clock 12
```

Add `mue` to the end of your shell profile to see it in every new terminal. `info`, `quote` and `weather` also take `--json`, for scripts.

Quotes and photos come from the packs you add, or from Mue if you have none. The greeting's photo is a real image in terminals that support Sixel, Kitty or iTerm2 images, such as Windows Terminal 1.22 and newer, and is made of blocks in others. It needs true colour and at least 75 columns.

Turn off tips with `mue config --hints off`.

## Building
Install [Rust](https://rustup.rs), then run:

```
cargo install --path .
```

## Testing
```
cargo test
cargo test -- --ignored   # uses the live API
```

## Releasing
Set the version in `Cargo.toml`, then push a tag for it, such as `v0.1.0`. GitHub Actions builds everything and publishes the release. The workflow is made by [dist](https://github.com/axodotdev/cargo-dist): change `dist-workspace.toml` and run `dist generate` instead of editing it.
