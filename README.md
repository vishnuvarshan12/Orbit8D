# Orbit8D

A lightweight Windows desktop app written in **Rust** that converts system audio into real-time **8D spatial audio** with reverb, shift speed, and beat-reactive **Dynamic 8D** modulation.

<img width="482" height="852" alt="image" src="https://github.com/user-attachments/assets/dbf72840-8839-4780-8d3c-ceb18be5bc5d" />

## How It Works (FxSound-Style Routing)

Apps like FxSound install a signed Windows kernel virtual audio driver so they can appear as a fake speaker and reroute audio to your headphones. Writing and signing a kernel WDM driver from scratch requires an EV code-signing certificate.

Instead, **Orbit8D** uses the same routing pipeline cleanly in pure Rust with a free signed virtual cable (**VB-CABLE**):

```text
Spotify / YouTube / Game
        │
        ▼
  CABLE Input   (set as Windows default playback device)
        │
        ▼
  CABLE Output  ──►  Orbit8D (8D panner + ITD + head shadow + reverb + Dynamic 8D)
                                        │
                                        ▼
                            Your Headphones / Speakers
```

## Quick Setup (Windows)

1. Install **VB-CABLE** (free virtual audio driver from VB-Audio) and reboot if prompted.
2. Open **Windows Settings → System → Sound** and set **Output** to `CABLE Input (VB-Audio Virtual Cable)`.
3. Build and run Orbit8D:
   ```powershell
   rustup update
   cargo run --release
   ```
4. Orbit8D auto-selects `CABLE Output` as Capture and your real headphones/speakers as Output. Click **Start 8D** and play music.

> Always use headphones/earbuds for the 8D effect — speakers don't preserve Interaural Time Difference (ITD) cues properly.

## Controls

| Control | What it does |
| --- | --- |
| **Shift Speed** | Time (in seconds) for one full 360° orbit around your head (`2.0s` – `20.0s`). |
| **Reverse direction** | Flips the orbit between counter-clockwise and clockwise. |
| **Reverbance** | Wet/dry mix of the built-in stereo Schroeder/Freeverb reverb. |
| **Room Size** | Controls reverb decay tail length (`20%` – `95%`). |
| **3D Depth (ITD/EQ)** | Intensity of Interaural Time Difference delay (~0.55 ms) and head-shadow low-pass filtering on the far ear. |
| **Output Gain** | Master volume with built-in soft limiting to prevent clipping. |
| **Dynamic 8D** | Tracks real-time RMS energy and bass (<140 Hz) onsets: speeds up during drops/choruses, slows down on quiet sections, boosts reverb slightly on bass hits, and gently flips orbit direction on heavy peaks. |
| **Bypass (A/B)** | Instant dry/wet toggle so you can compare original vs. 8D audio live. |

## Project Layout

- `src/main.rs` — `eframe`/`egui` UI, live 2D radar orbit visualizer, device dropdowns, and level meters.
- `src/audio.rs` — `cpal` 0.18.2 capture/playback bridge with lock-free `ringbuf` SPSC buffer and linear interpolation resampling when sample rates differ.
- `src/dsp.rs` — Zero-allocation per-sample 8D DSP engine (equal-power panner, ITD fractional delay, head-shadow LPF, stereo reverb, Dynamic 8D analyzer).
- `src/params.rs` — Lock-free `AtomicParams` and `AudioTelemetry` shared between UI and audio callback threads.

## Notes

- **Minimum Rust version**: `eframe`/`egui` 0.38.1 requires Rust `1.95.0` or newer. Run `rustup update` if Cargo reports an MSRV mismatch.
- **Audio underruns**: If you hear tiny crackles, close competing exclusive-mode audio apps or ensure `CABLE Output` and your headphones share the same sample rate (e.g., `48000 Hz` in Windows Sound Control Panel).
