use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

#[inline]
fn store_f32(slot: &AtomicU32, value: f32) {
    slot.store(value.to_bits(), Ordering::Relaxed);
}

#[inline]
fn load_f32(slot: &AtomicU32) -> f32 {
    f32::from_bits(slot.load(Ordering::Relaxed))
}

/// Lock-free snapshot read once per audio callback.
#[derive(Clone, Copy, Debug)]
pub struct ParamsSnapshot {
    pub shift_speed_hz: f32,
    pub reverb_mix: f32,
    pub reverb_size: f32,
    pub depth_3d: f32,
    pub dynamic_enabled: bool,
    pub dynamic_speed_enabled: bool,
    pub dynamic_speed_depth: f32,
    pub dynamic_flip_enabled: bool,
    pub dynamic_intensity: f32,
    pub output_gain: f32,
    pub reverse_direction: bool,
    pub bypass: bool,
}

/// Real-time parameters shared between the GUI thread and audio thread with zero locks.
pub struct AtomicParams {
    shift_speed_hz: AtomicU32,
    reverb_mix: AtomicU32,
    reverb_size: AtomicU32,
    depth_3d: AtomicU32,
    dynamic_enabled: AtomicBool,
    dynamic_speed_enabled: AtomicBool,
    dynamic_speed_depth: AtomicU32,
    dynamic_flip_enabled: AtomicBool,
    dynamic_intensity: AtomicU32,
    output_gain: AtomicU32,
    reverse_direction: AtomicBool,
    bypass: AtomicBool,
}

impl Default for AtomicParams {
    fn default() -> Self {
        Self {
            shift_speed_hz: AtomicU32::new(0.125_f32.to_bits()), // 8s per full orbit
            reverb_mix: AtomicU32::new(0.32_f32.to_bits()),
            reverb_size: AtomicU32::new(0.78_f32.to_bits()),
            depth_3d: AtomicU32::new(0.75_f32.to_bits()),
            dynamic_enabled: AtomicBool::new(true),
            dynamic_speed_enabled: AtomicBool::new(true),
            dynamic_speed_depth: AtomicU32::new(1.0_f32.to_bits()),
            dynamic_flip_enabled: AtomicBool::new(true),
            dynamic_intensity: AtomicU32::new(0.70_f32.to_bits()),
            output_gain: AtomicU32::new(1.0_f32.to_bits()),
            reverse_direction: AtomicBool::new(false),
            bypass: AtomicBool::new(false),
        }
    }
}

impl AtomicParams {
    pub fn snapshot(&self) -> ParamsSnapshot {
        ParamsSnapshot {
            shift_speed_hz: load_f32(&self.shift_speed_hz),
            reverb_mix: load_f32(&self.reverb_mix),
            reverb_size: load_f32(&self.reverb_size),
            depth_3d: load_f32(&self.depth_3d),
            dynamic_enabled: self.dynamic_enabled.load(Ordering::Relaxed),
            dynamic_speed_enabled: self.dynamic_speed_enabled.load(Ordering::Relaxed),
            dynamic_speed_depth: load_f32(&self.dynamic_speed_depth),
            dynamic_flip_enabled: self.dynamic_flip_enabled.load(Ordering::Relaxed),
            dynamic_intensity: load_f32(&self.dynamic_intensity),
            output_gain: load_f32(&self.output_gain),
            reverse_direction: self.reverse_direction.load(Ordering::Relaxed),
            bypass: self.bypass.load(Ordering::Relaxed),
        }
    }

    pub fn set_shift_speed_hz(&self, v: f32) {
        store_f32(&self.shift_speed_hz, v.clamp(0.02, 1.0));
    }
    pub fn set_reverb_mix(&self, v: f32) {
        store_f32(&self.reverb_mix, v.clamp(0.0, 1.0));
    }
    pub fn set_reverb_size(&self, v: f32) {
        store_f32(&self.reverb_size, v.clamp(0.15, 0.96));
    }
    pub fn set_depth_3d(&self, v: f32) {
        store_f32(&self.depth_3d, v.clamp(0.0, 1.0));
    }
    pub fn set_dynamic_enabled(&self, v: bool) {
        self.dynamic_enabled.store(v, Ordering::Relaxed);
    }
    pub fn set_dynamic_speed_enabled(&self, v: bool) {
        self.dynamic_speed_enabled.store(v, Ordering::Relaxed);
    }
    pub fn set_dynamic_speed_depth(&self, v: f32) {
        store_f32(&self.dynamic_speed_depth, v.clamp(0.0, 1.5));
    }
    pub fn set_dynamic_flip_enabled(&self, v: bool) {
        self.dynamic_flip_enabled.store(v, Ordering::Relaxed);
    }
    pub fn set_dynamic_intensity(&self, v: f32) {
        store_f32(&self.dynamic_intensity, v.clamp(0.0, 1.0));
    }
    pub fn set_output_gain(&self, v: f32) {
        store_f32(&self.output_gain, v.clamp(0.0, 1.5));
    }
    pub fn set_reverse_direction(&self, v: bool) {
        self.reverse_direction.store(v, Ordering::Relaxed);
    }
    pub fn set_bypass(&self, v: bool) {
        self.bypass.store(v, Ordering::Relaxed);
    }
}

/// Live telemetry pushed from the audio callback to the GUI visualizer.
#[derive(Default)]
pub struct AudioTelemetry {
    angle_rad: AtomicU32,
    energy: AtomicU32,
    bass_pulse: AtomicU32,
    peak_l: AtomicU32,
    peak_r: AtomicU32,
    dynamic_speed_mult: AtomicU32,
    input_sr: AtomicU32,
    output_sr: AtomicU32,
    underruns: AtomicU64,
}

impl AudioTelemetry {
    pub fn set_angle_rad(&self, v: f32) {
        store_f32(&self.angle_rad, v);
    }
    pub fn angle_rad(&self) -> f32 {
        load_f32(&self.angle_rad)
    }

    pub fn set_energy(&self, v: f32) {
        store_f32(&self.energy, v);
    }
    pub fn energy(&self) -> f32 {
        load_f32(&self.energy)
    }

    pub fn set_bass_pulse(&self, v: f32) {
        store_f32(&self.bass_pulse, v);
    }
    pub fn bass_pulse(&self) -> f32 {
        load_f32(&self.bass_pulse)
    }

    pub fn set_peaks(&self, l: f32, r: f32) {
        store_f32(&self.peak_l, l);
        store_f32(&self.peak_r, r);
    }
    pub fn peaks(&self) -> (f32, f32) {
        (load_f32(&self.peak_l), load_f32(&self.peak_r))
    }

    pub fn set_dynamic_speed_mult(&self, v: f32) {
        store_f32(&self.dynamic_speed_mult, v);
    }
    pub fn dynamic_speed_mult(&self) -> f32 {
        let v = load_f32(&self.dynamic_speed_mult);
        if v <= 0.0 { 1.0 } else { v }
    }

    pub fn set_sample_rates(&self, in_sr: u32, out_sr: u32) {
        self.input_sr.store(in_sr, Ordering::Relaxed);
        self.output_sr.store(out_sr, Ordering::Relaxed);
    }
    pub fn sample_rates(&self) -> (u32, u32) {
        (
            self.input_sr.load(Ordering::Relaxed),
            self.output_sr.load(Ordering::Relaxed),
        )
    }

    pub fn inc_underrun(&self) {
        self.underruns.fetch_add(1, Ordering::Relaxed);
    }
    pub fn reset_underruns(&self) {
        self.underruns.store(0, Ordering::Relaxed);
    }
    pub fn underruns(&self) -> u64 {
        self.underruns.load(Ordering::Relaxed)
    }
}
