<div align="center">

# Maré

**See your PC's memory as a liquid, and reclaim what sits idle without closing anything.**

[**Download for Windows**](https://github.com/MatheusANBS/mare/releases/latest) · [Português](README.md) · [Report a problem](https://github.com/MatheusANBS/mare/issues/new/choose)

<img src="docs/midia/limpeza.webp" width="860" alt="An amber liquid orb reads 85% used. After a click on the clean button it swirls, turns teal and drops to 56%, with 4.7 GB freed.">

</div>

Maré ("tide" in Portuguese) is a native memory cleaner for Windows, written in Rust. The orb shows your real RAM usage, and every result is measured before and after. The interface is in Brazilian Portuguese only for now.

## Install

Download `Instalar-Mare-x.y.z.exe` from the [latest release](https://github.com/MatheusANBS/mare/releases/latest), open it and click **Instalar**. It runs on 64-bit Windows 10 and 11, installs for your user only and does not ask for administrator rights.

The installer is not code-signed yet, so SmartScreen may warn you. Compare the file's SHA-256 with the one on the release page before running it.

## Features

- **Quick clean** trims idle memory from running programs, without administrator rights.
- **Deep clean** also empties the Windows standby cache, and asks for administrator rights only then.
- **Per-app view** with individual cleaning, and a shield to exclude an app from every clean.
- **Automatic mode** by usage threshold or interval, sparing the app you are using.
- **Tray mode** that uses about 2 MB with the window closed.

Windows already manages memory well. Cleaning helps when usage is near the limit, some of it comes back as you use your programs, and it will not make a PC with free memory faster.

Maré never uses the internet. Settings and history stay in `%APPDATA%\Mare`. Screenshots use sample data.

## Build

Requires [Rust](https://rustup.rs) 1.95+ and the Visual Studio C++ build tools.

```powershell
cargo run --release
```

## Contributing and license

Issues and pull requests in English are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). Released under the [MIT license](LICENSE), with [third-party notices](LICENCAS-TERCEIROS.md).
