<div align="center">

# otopod

**Turn a 24-minute anime episode into pure Japanese dialogue audio in under 3 seconds.**

[![Download Latest](https://img.shields.io/badge/Download-Latest_Release-89b4fa?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/otopod/releases/latest)
[![Quick Start](https://img.shields.io/badge/Quick_Start-Install-a6e3a1?style=for-the-badge&logo=linux&logoColor=1e1e2e)](#quick-start)
[![Usage](https://img.shields.io/badge/Usage-Commands-cba6f7?style=for-the-badge&logo=gnubash&logoColor=1e1e2e)](#usage)
[![Report Issue](https://img.shields.io/badge/Support-Issues-f38ba8?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/otopod/issues)

![Release](https://img.shields.io/github/v/release/Praveensenpai/otopod?style=flat-square&color=cba6f7)
![Platform](https://img.shields.io/badge/Platform-Linux-FCC624?style=flat-square&logo=linux&logoColor=black)
![License](https://img.shields.io/badge/License-MIT-89b4fa?style=flat-square)

</div>

---

## <img src="https://api.iconify.design/lucide/play-circle.svg?color=%23cba6f7" width="18" height="18" align="absmiddle" /> Showcase

<div align="center">
  <img src="assets/demo.gif" alt="otopod demo" width="800" />
</div>

---

## <img src="https://api.iconify.design/lucide/sparkles.svg?color=%23cba6f7" width="18" height="18" align="absmiddle" /> Features

| | Feature | What it does |
| :---: | :--- | :--- |
| <img src="https://api.iconify.design/lucide/zap.svg?color=%23f9e2af" width="16" height="16" /> | **Single-Pass Speed** | Condenses a full episode in 2–3 seconds with zero temp chunk files. |
| <img src="https://api.iconify.design/lucide/subtitles.svg?color=%2389b4fa" width="16" height="16" /> | **Auto Subtitle Match** | Finds matching `.ja.srt` or `.ja.ass` files right next to your video. |
| <img src="https://api.iconify.design/lucide/check-circle.svg?color=%23a6e3a1" width="16" height="16" /> | **Skips Already Done** | Remembers finished episodes and re-runs only when inputs change. |
| <img src="https://api.iconify.design/lucide/folder.svg?color=%23cba6f7" width="16" height="16" /> | **Ready for Listening** | Saves clean `.opus` files straight to `~/Music/immersionpod/current/`. |

---

## <img src="https://api.iconify.design/lucide/download.svg?color=%2389b4fa" width="18" height="18" align="absmiddle" /> Quick Start

Requires `ffmpeg` and synced Japanese subtitles (works great with [subsink](https://github.com/Praveensenpai/subsink)).

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/otopod/main/install.sh | bash
```

Update anytime:

```bash
otopod update
```

<details>
<summary>Build from source</summary>

```bash
git clone https://github.com/Praveensenpai/otopod.git
cd otopod && cargo build --release
install -Dm 755 target/release/otopod ~/.local/bin/otopod
```

</details>

---

## <img src="https://api.iconify.design/lucide/terminal.svg?color=%23a6e3a1" width="18" height="18" align="absmiddle" /> Usage

```bash
otopod                 # Pick videos interactively
otopod "Episode 01.mkv"# Condense one episode right away
otopod --force "Ep.mkv"# Re-condense even if already done
```

Change the save folder anytime in `~/.config/otopod/config.toml`.

---

## License

MIT License · [Praveensenpai](https://github.com/Praveensenpai)
