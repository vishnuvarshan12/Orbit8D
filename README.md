<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:0f172a,45:0284c7,100:7c3aed&height=220&section=header&text=Orbit8D&fontSize=72&fontColor=ffffff&animation=fadeIn&fontAlignY=38&desc=Vibecoded%20with%20Gemini%20Helium&descAlignY=64&descSize=22&descColor=e0f2fe" alt="Orbit8D Banner - Vibecoded with Gemini Helium" width="100%" />

<br />

<a href="https://github.com/vishnuvarshan12/Orbit8D">
  <img src="https://readme-typing-svg.demolab.com?font=Fira+Code&weight=600&size=20&duration=2600&pause=900&color=38D2FF&center=true&vCenter=true&width=680&lines=Real-time+Windows+system+audio+to+8D+spatial+audio;Dynamic+8D+with+beat-reactive+shift+speed+%26+drop+flips;Spotify+%2F+Now+Playing+controls+with+zero+API+keys;5+built-in+themes+%E2%80%A2+Custom+presets+%E2%80%A2+Auto-saved+settings" alt="Orbit8D Animated Tagline" />
</a>

<br />

<img src="https://img.shields.io/badge/Release-v0.3.0-7c3aed?style=for-the-badge" alt="Release v0.3.0" />
<img src="https://img.shields.io/badge/Vibecoded%20with-Gemini%20Helium-ec4899?style=for-the-badge&logo=googlegemini&logoColor=white" alt="Vibecoded with Gemini Helium" />
<img src="https://img.shields.io/badge/Rust-1.95%2B-ea580c?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.95+" />
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0284c7?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 10/11" />
<img src="https://img.shields.io/badge/GUI-egui%20%2F%20eframe-10b981?style=for-the-badge" alt="egui / eframe" />

<br /><br />

<div align="center">

<a href="https://vishnuvarshan12.github.io/Orbit8D/#demo">
  <img src="assets/orbit8d_demo.svg" alt="Orbit8D Live Demo Animation" width="100%" />
</a>

</div>


</div>


## ✨ Features

### 🎧 Audio & 8D DSP Engine
- **Real-Time 8D Spatialization:** Equal-power circular panning, Interaural Time Difference (**ITD**) fractional delay (`~0.55 ms`), and far-ear/rear head-shadow low-pass filtering for true around-the-head movement.
- **Built-In Stereo Reverb:** Zero-dependency Schroeder/Freeverb-style reverb with live **Reverbance** (wet/dry) and **Room Size** (decay tail) sliders.
- **Dynamic 8D:** Real-time RMS energy and bass (`<140 Hz`) onset tracking with an independent **Dynamic Shift Speed** toggle, **Speed Reactivity** slider (`0%`–`150%`), live `× speed` readout, and optional **Auto-flip on heavy drops**.
- **Low-Latency Presets:** Switch between **Ultra-Low** (`256`-frame buffer / `~5 ms` prefill), **Balanced** (`512` frames / `~10 ms` prefill), and **Safe** (OS default) with tight drift capping.

### 🔄 Windows Integration & UI
- **FxSound-Style Auto-Routing:** Automatically switches Windows' default playback device (`eConsole`, `eMultimedia`, `eCommunications`) to `CABLE Input` when you press **Start 8D**, and restores your real headphones on **Stop** or exit.
- **Spotify / Now Playing Bar:** Uses Windows **SMTC** to display track title, artist, and source app (prioritizing **Spotify**, with fallback to YouTube, Apple Music, etc.) with **Prev / Play-Pause / Next** controls—**no API keys or login required**.
- **Hideable Panels:** Toggle both the **Audio Devices** card (**`Devices`**) and **Now Playing** bar (**`♫`**) from the top header for a clean, compact player view.
- **5 Built-In Themes:** Switch live between **Cyber Cyan**, **Midnight Violet**, **Spotify Green**, **Sunset Ember**, and **Nord Frost**.
- **Presets & Auto-Save:** 5 curated presets plus custom preset saving/deletion (`%APPDATA%\Orbit8D\presets.ini`). All sliders, theme, panel visibility, devices, and latency mode auto-save on exit (`%APPDATA%\Orbit8D\settings.ini`).


## 🔀 How It Works (FxSound-Style Routing)

Apps like **FxSound** install a signed Windows kernel virtual audio driver so they can appear as a fake speaker and reroute audio to your headphones. Writing and EV-signing a kernel WDM driver requires an expensive certificate.

Instead, **Orbit8D** reproduces the exact same zero-feedback pipeline in pure **Rust** using a free signed virtual cable (**VB-CABLE**) and automatic default-output switching via **`IPolicyConfig`**:

```mermaid
flowchart LR
    A["Spotify / YouTube / Games"] --> B["CABLE Input (Virtual Speaker)"]
    B --> C["CABLE Output (Capture)"]
    C --> D["Orbit8D DSP (8D + ITD + Reverb + Dynamic 8D)"]
    D --> E["Your Headphones / Speakers"]
```

Under the hood, a lock-free **`ringbuf`** SPSC buffer and **`AtomicParams`** keep the audio callback completely wait-free while the **`egui`** interface renders smoothly at 60 fps.


## 🚀 Quick Setup (Windows)

### Option 1 — Ready-to-Run Release
1. **Download** `orbit8d.exe` (or the release `.zip` with `setup_virtual_cable.ps1`) from [Releases](https://github.com/vishnuvarshan12/Orbit8D/releases).
2. **Launch** `orbit8d.exe` on **Windows 10 / 11**.
3. **One-time driver setup:** If **VB-CABLE** isn't installed yet, click **Install Virtual Speaker** inside the app (reboot if Windows asks), then click **Refresh**.
4. **Listen:** Put on headphones, press **Start 8D**, and play music!

### Option 2 — Build From Source
```powershell
git clone [https://github.com/vishnuvarshan12/Orbit8D.git](https://github.com/vishnuvarshan12/Orbit8D.git)
cd Orbit8D
rustup update
cargo run --release
```

> **Tip:** Always use **headphones or earbuds** for the 8D effect — speakers don't preserve Interaural Time Difference (**ITD**) cues properly.


## 🎛️ Controls Reference

| Control | What It Does |
| --- | --- |
| **Shift Speed (Orbit)** | Time for one full 360° orbit around your head (`2.0 s/loop` – `20.0 s/loop`). |
| **Reverse direction** | Flips the orbit between counter-clockwise and clockwise. |
| **Reverbance** | Wet/dry mix of the built-in stereo Schroeder/Freeverb reverb (`0%` – `100%`). |
| **Room Size** | Controls reverb decay tail length (`20%` – `95%`). |
| **3D Depth (ITD/EQ)** | Intensity of ITD fractional delay (`~0.55 ms`) and head-shadow low-pass filtering (`0%` – `100%`). |
| **Output Gain** | Master volume (`0%` – `150%`) with built-in soft-clipping limiter. |
| **Dynamic 8D** | Master toggle + **Dynamic Intensity** slider for energy/bass-reactive modulation. |
| **Dynamic shift speed** | Independently modulates orbit speed (`0.35×` – `3.0×`) with the music, tuned by **Speed Reactivity** (`0%` – `150%`). |
| **Auto-flip on drops** | Gently reverses orbit direction on strong bass peaks (with cooldown). |
| **Bypass (A/B)** | Instant dry/wet toggle to compare original vs. 8D audio live. |
| **Devices / ♫ toggles** | Show or hide the **Audio Devices** routing card and the **Spotify Now Playing** bar. |


## 💾 Built-In Presets

| Preset | Character |
| --- | --- |
| **Classic 8D** | Smooth `8.0 s` orbit, balanced reverb (`32%`), natural Dynamic 8D. |
| **Concert Hall** | Wide `12.5 s` orbit, lush reverb (`56%`), big room tail (`90%`). |
| **Bass Drop (Dynamic)** | Punchy `5.5 s` orbit, **140%** Speed Reactivity, drop-flip enabled. |
| **Slow Drift (Chill)** | Hypnotic `16.0 s` loop, warm reverb (`44%`), gentle unidirectional sway. |
| **Intense Spin** | Rapid `3.2 s` reverse orbit, tight reverb, max **98%** 3D depth. |


## 🎨 Themes

| Theme | Palette |
| --- | --- |
| **Cyber Cyan** | `#38D2FF` electric cyan on dark obsidian |
| **Midnight Violet** | `#B870FF` neon violet on deep indigo |
| **Spotify Green** | `#1ED760` emerald green on charcoal black |
| **Sunset Ember** | `#FF8A4C` coral amber on warm espresso |
| **Nord Frost** | `#88C0D0` ice blue on cool slate |


## 🗂️ Project Layout

| File | Purpose |
| --- | --- |
| **`src/main.rs`** | `eframe`/`egui` UI, embedded icon, live 2D orbit visualizer, meters, themes, and presets |
| **`src/audio.rs`** | `cpal` `0.18.2` capture/playback bridge with lock-free `ringbuf` SPSC buffer, resampling, and latency presets |
| **`src/dsp.rs`** | Zero-allocation per-sample 8D DSP engine (equal-power panner, ITD delay, head-shadow LPF, reverb, Dynamic 8D) |
| **`src/params.rs`** | Lock-free `AtomicParams` and `AudioTelemetry` shared between UI and audio callback threads |
| **`src/win_audio_switch.rs`** | Windows `IPolicyConfig::SetDefaultEndpoint` auto-switcher and restorer |
| **`src/media.rs`** | Background Windows SMTC monitor (Spotify-first) with Play/Pause/Next/Prev controls |
| **`src/theme.rs`** | 5 built-in UI color palettes |
| **`src/presets.rs`** | Built-in presets and custom preset persistence (`%APPDATA%\Orbit8D\presets.ini`) |
| **`src/config.rs`** | Auto-save/load settings persistence (`%APPDATA%\Orbit8D\settings.ini`) |
| **`setup_virtual_cable.ps1`** | One-click PowerShell helper to download, extract, and launch the signed VB-CABLE installer |
| **`assets/`** | App icon (`orbit8d.ico`, `orbit8d.png`, and embedded `orbit8d_64.rgba`) |


## 📝 Notes & Troubleshooting

- **Minimum Rust version:** `eframe`/`egui` `0.38.1` requires **Rust `1.95.0` or newer**. Run `rustup update` if Cargo reports an MSRV mismatch.
- **Audio underruns / crackles:** Switch **Latency** from **Ultra-Low** to **Balanced** or **Safe**, close exclusive-mode apps, and ensure `CABLE Output` and your headphones share the same sample rate (**`48000 Hz`** in Windows Sound Control Panel).
- **Clean release rebuild:** If you replace files from a zip and Cargo skips recompiling, run `cargo clean -p orbit8d --release` followed by `cargo build --release`.


<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:7c3aed,55:0284c7,100:0f172a&height=110&section=footer&animation=fadeIn" alt="Footer wave" width="100%" />

<sub>Built for headphones. <strong>Vibecoded with Gemini Helium.</strong></sub>

</div>
