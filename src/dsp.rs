use std::f32::consts::{FRAC_PI_2, TAU};

use crate::params::ParamsSnapshot;

/// Simple 1-pole low-pass filter used for head-shadowing and bass extraction.
struct OnePoleLp {
    z: f32,
    coeff: f32,
}

impl OnePoleLp {
    fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        let mut f = Self { z: 0.0, coeff: 0.0 };
        f.set_cutoff(cutoff_hz, sample_rate);
        f
    }

    #[inline]
    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let fc = cutoff_hz.clamp(20.0, sample_rate * 0.45);
        self.coeff = (-TAU * fc / sample_rate).exp();
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        self.z = (1.0 - self.coeff) * x + self.coeff * self.z;
        self.z
    }
}

/// Fractional delay line (linear interpolation) for subtle Interaural Time Difference (ITD).
struct FracDelay {
    buf: Vec<f32>,
    write_idx: usize,
}

impl FracDelay {
    fn new(max_samples: usize) -> Self {
        Self {
            buf: vec![0.0; max_samples.max(4)],
            write_idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32, delay_samples: f32) -> f32 {
        let len = self.buf.len();
        self.buf[self.write_idx] = x;

        let d = delay_samples.clamp(0.0, (len - 2) as f32);
        let d_int = d as usize;
        let frac = d - d_int as f32;

        let idx0 = (self.write_idx + len - d_int) % len;
        let idx1 = (idx0 + len - 1) % len;
        let out = self.buf[idx0] * (1.0 - frac) + self.buf[idx1] * frac;

        self.write_idx = (self.write_idx + 1) % len;
        out
    }
}

/// Schroeder / Freeverb-style damped comb filter.
struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    filter_store: f32,
}

impl CombFilter {
    fn new(size: usize) -> Self {
        Self {
            buf: vec![0.0; size.max(1)],
            idx: 0,
            filter_store: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.filter_store = out * (1.0 - damp) + self.filter_store * damp;
        self.buf[self.idx] = input + self.filter_store * feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

/// Schroeder all-pass filter for smooth reverb diffusion.
struct AllPassFilter {
    buf: Vec<f32>,
    idx: usize,
}

impl AllPassFilter {
    fn new(size: usize) -> Self {
        Self {
            buf: vec![0.0; size.max(1)],
            idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

/// Lightweight stereo Schroeder/Freeverb reverb with zero external dependencies.
struct StereoReverb {
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    allpass_l: [AllPassFilter; 2],
    allpass_r: [AllPassFilter; 2],
}

impl StereoReverb {
    fn new(sample_rate: f32) -> Self {
        let scale = sample_rate / 44_100.0;
        let scaled = |n: usize| ((n as f32 * scale).round() as usize).max(16);
        let spread = scaled(23);

        Self {
            combs_l: [
                CombFilter::new(scaled(1116)),
                CombFilter::new(scaled(1277)),
                CombFilter::new(scaled(1422)),
                CombFilter::new(scaled(1557)),
            ],
            combs_r: [
                CombFilter::new(scaled(1116) + spread),
                CombFilter::new(scaled(1277) + spread),
                CombFilter::new(scaled(1422) + spread),
                CombFilter::new(scaled(1557) + spread),
            ],
            allpass_l: [
                AllPassFilter::new(scaled(556)),
                AllPassFilter::new(scaled(441)),
            ],
            allpass_r: [
                AllPassFilter::new(scaled(556) + spread),
                AllPassFilter::new(scaled(441) + spread),
            ],
        }
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32, room_size: f32) -> (f32, f32) {
        let input = (in_l + in_r) * 0.12;
        let feedback = room_size.clamp(0.15, 0.96);
        let damp = 0.28;

        let mut out_l = 0.0;
        let mut out_r = 0.0;

        for c in &mut self.combs_l {
            out_l += c.process(input, feedback, damp);
        }
        for c in &mut self.combs_r {
            out_r += c.process(input, feedback, damp);
        }

        for ap in &mut self.allpass_l {
            out_l = ap.process(out_l);
        }
        for ap in &mut self.allpass_r {
            out_r = ap.process(out_r);
        }

        (out_l, out_r)
    }
}

/// Real-time 8D spatial DSP engine with:
/// - Equal-power circular panning
/// - Interaural Time Difference (ITD) fractional delay
/// - Head-shadow low-pass filtering
/// - Stereo Freeverb-style reverb
/// - Dynamic 8D beat/energy reactive modulation
pub struct Orbit8dDsp {
    sample_rate: f32,
    phase: f32,
    delay_l: FracDelay,
    delay_r: FracDelay,
    shadow_l: OnePoleLp,
    shadow_r: OnePoleLp,
    bass_lp: OnePoleLp,
    reverb: StereoReverb,

    // Dynamic 8D envelope followers
    env_rms: f32,
    env_bass_fast: f32,
    env_bass_slow: f32,
    bass_pulse: f32,
    dyn_speed_mult: f32,
    dyn_flip_sign: f32,
    flip_cooldown_samples: u32,

    // UI telemetry meters
    peak_l: f32,
    peak_r: f32,
}

impl Orbit8dDsp {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let max_itd = (sr * 0.0025).ceil() as usize + 4; // 2.5 ms headroom
        Self {
            sample_rate: sr,
            phase: 0.0,
            delay_l: FracDelay::new(max_itd),
            delay_r: FracDelay::new(max_itd),
            shadow_l: OnePoleLp::new(18_000.0, sr),
            shadow_r: OnePoleLp::new(18_000.0, sr),
            bass_lp: OnePoleLp::new(140.0, sr),
            reverb: StereoReverb::new(sr),
            env_rms: 0.0,
            env_bass_fast: 0.0,
            env_bass_slow: 0.0,
            bass_pulse: 0.0,
            dyn_speed_mult: 1.0,
            dyn_flip_sign: 1.0,
            flip_cooldown_samples: 0,
            peak_l: 0.0,
            peak_r: 0.0,
        }
    }

    #[inline]
    pub fn angle_rad(&self) -> f32 {
        self.phase
    }

    #[inline]
    pub fn energy(&self) -> f32 {
        self.env_rms.clamp(0.0, 1.0)
    }

    #[inline]
    pub fn bass_pulse(&self) -> f32 {
        self.bass_pulse.clamp(0.0, 1.0)
    }

    #[inline]
    pub fn dynamic_speed_mult(&self) -> f32 {
        self.dyn_speed_mult
    }

    #[inline]
    pub fn take_peaks(&mut self) -> (f32, f32) {
        let out = (self.peak_l, self.peak_r);
        self.peak_l *= 0.85;
        self.peak_r *= 0.85;
        out
    }

    #[inline]
    fn soft_limit(x: f32) -> f32 {
        if x.abs() <= 0.92 {
            x
        } else {
            x.signum() * (0.92 + 0.08 * ((x.abs() - 0.92) / 0.08).tanh())
        }
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, params: &ParamsSnapshot) -> (f32, f32) {
        // 1. Analyze energy & bass for Dynamic 8D and the live visualizer.
        let mono_raw = 0.5 * (in_l + in_r);
        let abs_mono = mono_raw.abs();
        let bass = self.bass_lp.process(mono_raw).abs();

        let atk_rms = 0.008;
        let rel_rms = 0.00025;
        let c_rms = if abs_mono > self.env_rms { atk_rms } else { rel_rms };
        self.env_rms += c_rms * (abs_mono - self.env_rms);

        let atk_bf = 0.015;
        let rel_bf = 0.0008;
        let c_bf = if bass > self.env_bass_fast { atk_bf } else { rel_bf };
        self.env_bass_fast += c_bf * (bass - self.env_bass_fast);

        let c_bs = 0.00008;
        self.env_bass_slow += c_bs * (bass - self.env_bass_slow);

        let bass_onset = (self.env_bass_fast - self.env_bass_slow * 1.15).max(0.0);
        let target_pulse = (bass_onset * 6.5).clamp(0.0, 1.0);
        if target_pulse > self.bass_pulse {
            self.bass_pulse += 0.15 * (target_pulse - self.bass_pulse);
        } else {
            self.bass_pulse *= 0.9992;
        }

        if self.flip_cooldown_samples > 0 {
            self.flip_cooldown_samples -= 1;
        }

        // Bypass mode: pass audio straight through while keeping meters alive.
        if params.bypass {
            let out_l = Self::soft_limit(in_l * params.output_gain);
            let out_r = Self::soft_limit(in_r * params.output_gain);
            self.peak_l = self.peak_l.max(out_l.abs());
            self.peak_r = self.peak_r.max(out_r.abs());
            self.dyn_speed_mult = 1.0;
            return (out_l, out_r);
        }

        // 2. Dynamic 8D modulation: reactive shift speed + optional direction flips on heavy drops.
        let target_speed_mult = if params.dynamic_enabled {
            let dyn_amt = params.dynamic_intensity;
            let energy_norm = (self.env_rms * 3.0).clamp(0.0, 1.0);

            if params.dynamic_flip_enabled {
                if self.bass_pulse > 0.78 && dyn_amt > 0.4 && self.flip_cooldown_samples == 0 {
                    self.dyn_flip_sign = -self.dyn_flip_sign;
                    self.flip_cooldown_samples = (self.sample_rate * 2.8) as u32;
                }
            } else {
                self.dyn_flip_sign = 1.0;
            }

            if params.dynamic_speed_enabled {
                let speed_depth = params.dynamic_speed_depth;
                let boost = (energy_norm - 0.30) * 1.65 + self.bass_pulse * 1.15;
                (1.0 + boost * dyn_amt * speed_depth).clamp(0.35, 3.0)
            } else {
                1.0
            }
        } else {
            self.dyn_flip_sign = 1.0;
            1.0
        };
        self.dyn_speed_mult += 0.0008 * (target_speed_mult - self.dyn_speed_mult);

        // 3. Advance circular orbit angle (0..TAU).
        let base_dir = if params.reverse_direction { -1.0 } else { 1.0 };
        let dir = base_dir * self.dyn_flip_sign;
        let phase_inc = TAU * params.shift_speed_hz * self.dyn_speed_mult / self.sample_rate;
        self.phase = (self.phase + dir * phase_inc).rem_euclid(TAU);

        // 4. Spatial coordinates on the horizontal circle around the listener's head.
        let pan = self.phase.sin(); // -1.0 = left, +1.0 = right
        let front_back = self.phase.cos(); // +1.0 = front, -1.0 = behind

        // Keep a touch of original stereo image while emphasizing the orbiting mono core.
        let orbit_mix = 0.85;
        let src_l = mono_raw * orbit_mix + in_l * (1.0 - orbit_mix);
        let src_r = mono_raw * orbit_mix + in_r * (1.0 - orbit_mix);

        // Equal-power panning law so perceived volume stays constant around the head.
        let norm = (pan + 1.0) * 0.5;
        let gain_l = (norm * FRAC_PI_2).cos();
        let gain_r = (norm * FRAC_PI_2).sin();

        // 5. Interaural Time Difference (ITD): delay the far ear by up to ~0.55 ms.
        let max_itd_samples = self.sample_rate * 0.00055 * params.depth_3d;
        let delay_samples_l = norm * max_itd_samples; // source right -> delay left
        let delay_samples_r = (1.0 - norm) * max_itd_samples; // source left -> delay right

        let itd_l = self.delay_l.process(src_l, delay_samples_l);
        let itd_r = self.delay_r.process(src_r, delay_samples_r);

        // 6. Head-shadow low-pass filtering: darken the far ear and slightly darken when behind.
        let rear_factor = ((1.0 - front_back) * 0.5) * params.depth_3d; // 0 front, 1 back
        let far_l = norm * params.depth_3d;
        let far_r = (1.0 - norm) * params.depth_3d;

        let cutoff_l = (18_000.0 - far_l * 14_200.0 - rear_factor * 2_800.0).clamp(1_600.0, 18_000.0);
        let cutoff_r = (18_000.0 - far_r * 14_200.0 - rear_factor * 2_800.0).clamp(1_600.0, 18_000.0);
        self.shadow_l.set_cutoff(cutoff_l, self.sample_rate);
        self.shadow_r.set_cutoff(cutoff_r, self.sample_rate);

        let pan_l = self.shadow_l.process(itd_l) * gain_l;
        let pan_r = self.shadow_r.process(itd_r) * gain_r;

        // 7. Stereo reverb (slightly deeper when orbiting behind the head or during dynamic swells).
        let dyn_reverb_boost = if params.dynamic_enabled {
            self.bass_pulse * 0.14 * params.dynamic_intensity
        } else {
            0.0
        };
        let eff_reverb = (params.reverb_mix + rear_factor * 0.10 + dyn_reverb_boost).clamp(0.0, 1.0);
        let (rev_l, rev_r) = self.reverb.process(pan_l, pan_r, params.reverb_size);

        let dry = 1.0 - eff_reverb * 0.45;
        let out_l = Self::soft_limit((pan_l * dry + rev_l * eff_reverb) * params.output_gain);
        let out_r = Self::soft_limit((pan_r * dry + rev_r * eff_reverb) * params.output_gain);

        self.peak_l = self.peak_l.max(out_l.abs());
        self.peak_r = self.peak_r.max(out_r.abs());

        (out_l, out_r)
    }
}
