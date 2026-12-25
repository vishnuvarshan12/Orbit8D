<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:0f172a,45:0284c7,100:7c3aed&height=220&section=header&text=Orbit8D&fontSize=72&fontColor=ffffff&animation=fadeIn&fontAlignY=38&desc=Vibecoded%20with%20Gemini%20Helium&descAlignY=64&descSize=22&descColor=e0f2fe" alt="Orbit8D Banner - Vibecoded with Gemini Helium" width="100%" />

<a href="https://github.com/vishnuvarshan12/Orbit8D"> <img src="https://readme-typing-svg.demolab.com?font=Fira+Code&weight=600&size=20&duration=2600&pause=900&color=38D2FF&center=true&vCenter=true&width=680&lines=Real-time+Windows+system+audio+to+8D+spatial+audio;Dynamic+8D+with+beat-reactive+shift+speed+%26+drop+flips;Spotify+%2F+Now+Playing+controls+with+zero+API+keys;5+built-in+themes+%E2%80%A2+Custom+presets+%E2%80%A2+Auto-saved+settings" alt="Typing animation" /> </a>

<p> <img src="https://img.shields.io/badge/Release-v0.3.0-7c3aed?style=for-the-badge" alt="Release v0.3.0" /> <img src="https://img.shields.io/badge/Vibecoded%20with-Gemini%20Helium-ec4899?style=for-the-badge&logo=googlegemini&logoColor=white" alt="Vibecoded with Gemini Helium" /> <img src="https://img.shields.io/badge/Rust-1.95%2B-ea580c?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.95+" /> <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0284c7?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 10/11" /> <img src="https://img.shields.io/badge/GUI-egui%20%2F%20eframe-10b981?style=for-the-badge" alt="egui / eframe" /> </p>

<br />

<img width="482" height="852" alt="Orbit8D Screenshot" src="https://github.com/user-attachments/assets/dbf72840-8839-4780-8d3c-ceb18be5bc5d" />

</div>

✨ Features

Feature

Details

🎧 Real-Time 8D DSP

Equal-power circular panning, Interaural Time Difference (ITD) fractional delay (~0.55 ms), and far-ear/rear head-shadow low-pass filtering for true around-the-head immersion.

🌊 Stereo Reverb

Built-in zero-dependency Schroeder/Freeverb-style reverb with live Reverbance (wet/dry) and Room Size (tail) controls.

⚡ Dynamic 8D

Real-time RMS energy and bass (<140 Hz) onset tracking with an independent Dynamic Shift Speed toggle, Speed Reactivity slider (0%–150%), live × speed readout, and optional Auto-flip on heavy drops.

🔄 FxSound-Style Auto-Routing

Auto-switches Windows' default playback device (eConsole, eMultimedia, eCommunications) to CABLE Input when you press Start 8D, and automatically restores your real headphones on Stop or exit.

♫ Spotify / Now Playing Bar

Uses Windows SMTC to display track title, artist, and source app (prioritizing Spotify, with fallback to YouTube, Apple Music, etc.) with Prev / Play-Pause / Next controls—no API keys or OAuth needed. Hide anytime via ♫.

🎨 5 Built-In Themes

Switch live between Cyber Cyan, Midnight Violet, Spotify Green, Sunset Ember, and Nord Frost.

💾 Presets & Auto-Save

5 built-in presets plus custom preset saving/deletion (%APPDATA%\Orbit8D\presets.ini). All sliders, theme, panel visibility, devices, and latency mode auto-save on exit (%APPDATA%\Orbit8D\settings.ini).

👁️ Hideable Panels

Toggle both Now Playing (♫) and Audio Devices (Devices) in the header for a clean, minimalist player layout.

🚀 Low-Latency Presets

Switch between Ultra-Low (256-frame buffer / ~5 ms prefill), Balanced (512 frames / ~10 ms prefill), and Safe (OS default) with tight drift capping.

🔀 How It Works (FxSound-Style Routing)

Apps like FxSound install a signed Windows kernel virtual audio driver so they can appear as a fake speaker and reroute audio to your headphones. Writing and EV-signing a kernel WDM driver requires an expensive certificate.

Instead, Orbit8D reproduces the exact same zero-feedback pipeline cleanly in pure Rust with a free signed virtual cable (VB-CABLE) and automatic default-output switching via IPolicyConfig:

flowchart LR
    A["Spotify / YouTube / Games"] --> B["CABLE Input (Virtual Speaker)"]
    B --> C["CABLE Output (Capture)"]
    C --> D["Orbit8D DSP (8D + ITD + Reverb + Dynamic 8D)"]
    D --> E["Your Headphones / Speakers"]

Under the hood, a lock-free ringbuf SPSC buffer and AtomicParams keep the audio callback completely wait-free while the egui UI runs smoothly at 60 fps.

🚀 Quick Setup (Windows)

Option A — Ready-to-Run Release

Download orbit8d.exe (or the release .zip with setup_virtual_cable.ps1) from Releases.

Run orbit8d.exe on Windows 10 / 11.

If VB-CABLE isn't installed yet, click Install Virtual Speaker inside the app (or install it from VB-Audio) and reboot if prompted, then click Refresh.

Put on headphones, press Start 8D, and play music!

Option B — Build From Source

git clone https://github.com/vishnuvarshan12/Orbit8D.git
cd Orbit8D
rustup update
cargo run --release

Always use headphones or earbuds for the 8D effect — speakers don't preserve Interaural Time Difference (ITD) cues properly.

🎛️ Controls & Built-In Presets

Control

What it does

Shift Speed (Orbit)

Time for one full 360° orbit around your head (2.0 s/loop – 20.0 s/loop).

Reverse direction

Flips the orbit between counter-clockwise and clockwise.

Reverbance

Wet/dry mix of the built-in stereo Schroeder/Freeverb reverb (0% – 100%).

Room Size

Controls reverb decay tail length (20% – 95%).

3D Depth (ITD/EQ)

Intensity of ITD fractional delay (~0.55 ms) and head-shadow low-pass filtering (0% – 100%).

Output Gain

Master volume (0% – 150%) with built-in soft-clipping limiter.

Dynamic 8D

Master toggle + Dynamic Intensity slider for energy/bass-reactive modulation.

Dynamic shift speed

Independently modulates orbit speed (0.35× – 3.0×) with the music, tuned by Speed Reactivity (0% – 150%).

Auto-flip on drops

Gently reverses orbit direction on strong bass peaks (with cooldown).

Bypass (A/B)

Instant dry/wet toggle to compare original vs. 8D audio live.

Devices / ♫ toggles

Show or hide the Audio Devices routing card and the Spotify Now Playing bar.

Built-in Presets: Classic 8D • Concert Hall • Bass Drop (Dynamic) • Slow Drift (Chill) • Intense Spin — plus your own saved custom presets.

🎨 Themes

Theme

Accent

Cyber Cyan

#38D2FF electric cyan on dark obsidian

Midnight Violet

#B870FF neon violet on deep indigo

Spotify Green

#1ED760 emerald green on charcoal black

Sunset Ember

#FF8A4C coral amber on warm espresso

Nord Frost

#88C0D0 ice blue on cool slate

🗂️ Project Layout

<details> <summary><strong>Click to expand source files</strong></summary>

File

Purpose

src/main.rs

eframe/egui UI, embedded icon, live 2D orbit visualizer, meters, themes, and presets

src/audio.rs

cpal 0.18.2 capture/playback bridge with lock-free ringbuf SPSC buffer, resampling, and latency presets

src/dsp.rs

Zero-allocation per-sample 8D DSP engine (equal-power panner, ITD delay, head-shadow LPF, reverb, Dynamic 8D)

src/params.rs

Lock-free AtomicParams and AudioTelemetry shared between UI and audio callback threads

src/win_audio_switch.rs

Windows IPolicyConfig::SetDefaultEndpoint auto-switcher and restorer

src/media.rs

Background Windows SMTC monitor (Spotify-first) with Play/Pause/Next/Prev controls

src/theme.rs

5 built-in UI color palettes

src/presets.rs

Built-in presets and custom preset persistence (%APPDATA%\Orbit8D\presets.ini)

src/config.rs

Auto-save/load settings persistence (%APPDATA%\Orbit8D\settings.ini)

setup_virtual_cable.ps1

One-click PowerShell helper to download, extract, and launch the signed VB-CABLE installer

assets/

App icon (orbit8d.ico, orbit8d.png, and embedded orbit8d_64.rgba)

</details>

📝 Notes & Troubleshooting

Minimum Rust version: eframe/egui 0.38.1 requires Rust 1.95.0 or newer. Run rustup update if Cargo reports an MSRV mismatch.

Audio underruns / crackles: Switch Latency from Ultra-Low to Balanced or Safe, close exclusive-mode apps, and ensure CABLE Output and your headphones share the same sample rate (48000 Hz in Windows Sound Control Panel).

Clean release rebuild: If you replace files from a zip and Cargo skips recompiling, run cargo clean -p orbit8d --release followed by cargo build --release.

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:7c3aed,55:0284c7,100:0f172a&height=110&section=footer&animation=fadeIn" alt="Footer wave" width="100%" />

<sub>Built for headphones. <strong>Vibecoded with Gemini Helium.</strong></sub>

</div>
