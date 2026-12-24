<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:0f172a,45:0284c7,100:7c3aed&height=210&section=header&text=Orbit8D&fontSize=68&fontColor=ffffff&fontAlignY=38&desc=Vibecoded%20with%20Gemini%20Helium&descAlignY=64&descSize=22&descColor=e0f2fe" alt="Orbit8D Banner - Vibecoded with Gemini Helium" width="100%" />

<p> <img src="https://img.shields.io/badge/Vibecoded%20with-Gemini%20Helium-7c3aed?style=for-the-badge&logo=googlegemini&logoColor=white" alt="Vibecoded with Gemini Helium" /> <img src="https://img.shields.io/badge/Rust-1.95%2B-ea580c?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.95+" /> <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0284c7?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 10/11" /> <img src="https://img.shields.io/badge/GUI-egui%20%2F%20eframe-10b981?style=for-the-badge" alt="GUI egui/eframe" /> <img src="https://img.shields.io/badge/Audio-Real--Time%208D%20DSP-ec4899?style=for-the-badge" alt="Real-Time 8D DSP" /> </p>

<p><strong>Turn any Windows system audio—music, YouTube, or games—into real-time 8D spatial audio.</strong></p>

</div>

✨ Highlights

🔄 FxSound-Style Auto-Routing — Uses a virtual speaker (VB-CABLE) with a built-in one-click setup script and automatically switches Windows' default playback device (eConsole, eMultimedia, eCommunications) when you press Start 8D, then restores your real headphones when you click Stop or close the app.

🎧 True 3D Spatialization — Combines equal-power circular panning, Interaural Time Difference (ITD) fractional delay (~0.55 ms), and far-ear/rear head-shadow low-pass filtering so sound feels like it actually orbits around your head.

🌊 Stereo Reverb Engine — Built-in zero-dependency Schroeder/Freeverb-style reverb with live Reverbance (wet/dry) and Room Size (decay tail) sliders.

⚡ Dynamic 8D — Tracks real-time RMS energy and bass (<140 Hz) onsets to speed up during drops, slow down during quiet parts, swell reverb slightly on hits, and gently reverse orbit direction on heavy peaks.

🚀 Low-Latency Presets — Choose Ultra-Low (256-frame buffer / ~5 ms prefill), Balanced (512 frames / ~10 ms prefill), or Safe (OS default) with tight drift capping.

📡 Live 2D Orbit Visualizer — Radar-style visualizer showing the orbiting sound source, trailing arc, angle readout, Dynamic 8D speed multiplier, and L/R peak meters.

🔀 How Audio Flows

flowchart LR
    A["Spotify / YouTube / Games"] --> B["CABLE Input (Virtual Speaker)"]
    B --> C["CABLE Output (Capture)"]
    C --> D["Orbit8D DSP (8D + ITD + Reverb + Dynamic 8D)"]
    D --> E["Your Headphones / Speakers"]

Orbit8D uses a lock-free ringbuf SPSC buffer and atomic parameter sharing (AtomicParams), so tweaking sliders in the GUI never blocks or locks the real-time audio thread.

🚀 Quick Start (Windows)

Install Rust (requires Rust 1.95.0+ for eframe/egui 0.38.1):

rustup update

Build and launch Orbit8D:

cargo run --release

One-time virtual speaker setup:

If VB-CABLE isn't installed yet, click Install Virtual Speaker inside Orbit8D (it runs setup_virtual_cable.ps1 to download, extract, and launch VBCABLE_Setup_x64.exe as Admin).

Click Refresh (or reboot if Windows asks).

Hit Start 8D and play music with headphones on!

Tip for lowest latency: Open VBCABLE_ControlPanel.exe as Admin to lower VB-CABLE's internal Max Latency, and keep both CABLE Output and your headphones set to 48000 Hz in Windows Sound settings.

🎛️ Controls Reference

Control

Description

Capture / Output

Selects the virtual capture cable (CABLE Output) and your real headphones/speakers.

Latency

Switches between Ultra-Low (~5 ms buf), Balanced (~10 ms buf), and Safe (OS default).

Auto-switch Windows output

Switches Windows' default output to CABLE Input on Start and restores your real device on Stop/exit.

Bypass (A/B)

Instant dry/wet toggle to compare original vs. 8D audio live.

Shift Speed (Orbit)

Time for one full 360° orbit (2.0 s/loop to 20.0 s/loop).

Reverse direction

Flips the rotation between counter-clockwise and clockwise.

Reverbance

Wet/dry mix of the stereo reverb (0% – 100%).

Room Size

Controls reverb decay tail length (20% – 95%).

3D Depth (ITD/EQ)

Intensity of ITD delay and head-shadow low-pass filtering (0% – 100%).

Output Gain

Master volume (0% – 150%) with a soft-clipping limiter to prevent harsh distortion.

Dynamic 8D

Toggle and intensity slider (0% – 100%) for bass/energy-reactive motion.

🗂️ Project Structure

File

Purpose

src/main.rs

eframe/egui dark-mode UI, 2D orbit visualizer, meters, and installer banner

src/audio.rs

cpal 0.18.2 capture/playback bridge with ringbuf SPSC buffer, resampling, and latency presets

src/dsp.rs

Zero-allocation 8D DSP engine (panner, ITD delay, head-shadow LPF, reverb, Dynamic 8D)

src/params.rs

Lock-free AtomicParams and AudioTelemetry shared between GUI and audio threads

src/win_audio_switch.rs

Windows IPolicyConfig::SetDefaultEndpoint auto-switcher and restorer

setup_virtual_cable.ps1

One-click PowerShell helper to download, extract, and launch the signed VB-CABLE installer

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:7c3aed,55:0284c7,100:0f172a&height=100&section=footer" alt="Footer wave" width="100%" />

<sub>Built for headphones. <strong>Vibecoded with Gemini Helium.</strong></sub>

</div>
