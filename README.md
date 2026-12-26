![A new tab, in your terminal. The mue command showing a photo, greeting, quote and the weather](.github/banner.webp)

<h1 align="center">Mue CLI</h1>

<p align="center">Photos, quotes, weather and wallpapers from Mue, in your terminal.</p>

<p align="center">
  <a href="https://muetab.com">Website</a> ·
  <a href="https://github.com/mue/cli/releases">Releases</a> ·
  <a href="https://discord.gg/zv8C9F8">Discord</a>
</p>

It brings [Mue](https://github.com/mue/mue) to people who spend more time in a terminal than in a browser. Every photo, quote pack and photo pack is the same as in the extension.

## Installing

On macOS and Linux:

```bash
curl -LsSf https://github.com/mue/cli/releases/latest/download/mue-cli-installer.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://github.com/mue/cli/releases/latest/download/mue-cli-installer.ps1 | iex
```

Run it again to update. You can also download it from the [releases page](https://github.com/mue/cli/releases), or run `cargo install --git https://github.com/mue/cli` if you have Rust.

## Usage

```bash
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

## Development

Install [Rust](https://rustup.rs), then run:

```bash
cargo install --path .
```

### Testing

```bash
cargo test
cargo test -- --ignored   # uses the live API
```

## Releasing

Set the version in `Cargo.toml`, then push a tag for it, such as `v0.1.0`. GitHub Actions builds everything and publishes the release. The workflow is made by [dist](https://github.com/axodotdev/cargo-dist): change `dist-workspace.toml` and run `dist generate` instead of editing it.

## Help and contributing

Ask questions and share ideas on [Discord](https://discord.gg/zv8C9F8). Found a bug? [Open an issue](https://github.com/mue/cli/issues). For a security problem, follow our [security policy](https://github.com/mue/.github/blob/main/SECURITY.md) instead.

Pull requests are welcome. Read the [contributing guidelines](https://github.com/mue/.github/blob/main/CONTRIBUTING.md) and our [Code of Conduct](https://github.com/mue/.github/blob/main/CODE_OF_CONDUCT.md) first.

## License

[MIT](LICENSE) © The Mue Authors
