use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedBufferSize,
};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

use crate::dsp::Orbit8dDsp;
use crate::params::{AtomicParams, AudioTelemetry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatencyMode {
    UltraLow,
    Balanced,
    Safe,
}

impl LatencyMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::UltraLow => "Ultra-Low (~5 ms buf)",
            Self::Balanced => "Balanced (~10 ms buf)",
            Self::Safe => "Safe (OS default)",
        }
    }

    pub fn target_frames(self) -> Option<u32> {
        match self {
            Self::UltraLow => Some(256),
            Self::Balanced => Some(512),
            Self::Safe => None,
        }
    }

    /// Stereo prefill sample count (L+R interleaved) before output playback starts.
    pub fn prefill_samples(self, sample_rate: u32) -> usize {
        let sr = sample_rate as usize;
        let frames = match self {
            Self::UltraLow => (sr / 200).max(128), // ~5 ms
            Self::Balanced => (sr / 100).max(256), // ~10 ms
            Self::Safe => (sr / 50).max(512),      // ~20 ms
        };
        frames * 2
    }

    /// Hard ceiling for buffered samples before gently dropping oldest frames to cap latency drift.
    pub fn max_drift_samples(self, prefill_samples: usize) -> usize {
        match self {
            Self::UltraLow => prefill_samples * 4, // ~20 ms cap
            Self::Balanced => prefill_samples * 4, // ~40 ms cap
            Self::Safe => prefill_samples * 6,     // ~120 ms cap
        }
    }
}

fn pick_buffer_size(supported: &SupportedBufferSize, desired: Option<u32>) -> BufferSize {
    let Some(target) = desired else {
        return BufferSize::Default;
    };
    match supported {
        SupportedBufferSize::Range { min, max } => BufferSize::Fixed(target.clamp(*min, *max)),
        SupportedBufferSize::Unknown => BufferSize::Fixed(target),
    }
}

pub struct DeviceList {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
}

pub fn list_devices() -> DeviceList {
    let host = cpal::default_host();
    let inputs = host
        .input_devices()
        .map(|it| it.map(|d| d.to_string()).collect::<Vec<_>>())
        .unwrap_or_default();
    let outputs = host
        .output_devices()
        .map(|it| it.map(|d| d.to_string()).collect::<Vec<_>>())
        .unwrap_or_default();

    let default_input = host.default_input_device().map(|d| d.to_string());
    let default_output = host.default_output_device().map(|d| d.to_string());

    DeviceList {
        inputs,
        outputs,
        default_input,
        default_output,
    }
}

/// Prefer VB-CABLE Output as capture source (FxSound-style virtual speaker loop).
pub fn suggest_input(list: &DeviceList) -> Option<String> {
    list.inputs
        .iter()
        .find(|n| {
            let l = n.to_lowercase();
            l.contains("cable output") || l.contains("vb-audio") || l.contains("virtual")
        })
        .cloned()
        .or_else(|| list.default_input.clone())
        .or_else(|| list.inputs.first().cloned())
}

/// Avoid selecting CABLE Input as the physical output to prevent feedback loops.
pub fn suggest_output(list: &DeviceList) -> Option<String> {
    if let Some(def) = &list.default_output {
        let l = def.to_lowercase();
        if !l.contains("cable input") && !l.contains("vb-audio virtual") {
            return Some(def.clone());
        }
    }
    list.outputs
        .iter()
        .find(|n| {
            let l = n.to_lowercase();
            !l.contains("cable input") && !l.contains("vb-audio")
        })
        .cloned()
        .or_else(|| list.default_output.clone())
        .or_else(|| list.outputs.first().cloned())
}

fn find_input_device(name: &str) -> Result<Device, String> {
    let host = cpal::default_host();
    if let Ok(mut devs) = host.input_devices() {
        if let Some(dev) = devs.find(|d| d.to_string() == name) {
            return Ok(dev);
        }
    }
    Err(format!("Input device not found: {name}"))
}

fn find_output_device(name: &str) -> Result<Device, String> {
    let host = cpal::default_host();
    if let Ok(mut devs) = host.output_devices() {
        if let Some(dev) = devs.find(|d| d.to_string() == name) {
            return Ok(dev);
        }
    }
    Err(format!("Output device not found: {name}"))
}

pub struct AudioEngine {
    _input_stream: Stream,
    _output_stream: Stream,
}

impl AudioEngine {
    pub fn start(
        input_name: &str,
        output_name: &str,
        latency: LatencyMode,
        params: Arc<AtomicParams>,
        telemetry: Arc<AudioTelemetry>,
    ) -> Result<Self, String> {
        let in_dev = find_input_device(input_name)?;
        let out_dev = find_output_device(output_name)?;

        let in_supported = in_dev
            .default_input_config()
            .map_err(|e| format!("Failed to read input config: {e}"))?;
        let out_supported = out_dev
            .default_output_config()
            .map_err(|e| format!("Failed to read output config: {e}"))?;

        let in_format = in_supported.sample_format();
        let out_format = out_supported.sample_format();
        let desired_frames = latency.target_frames();
        let in_buf = pick_buffer_size(in_supported.buffer_size(), desired_frames);
        let out_buf = pick_buffer_size(out_supported.buffer_size(), desired_frames);

        let mut in_config: StreamConfig = in_supported.into();
        let mut out_config: StreamConfig = out_supported.into();
        in_config.buffer_size = in_buf;
        out_config.buffer_size = out_buf;

        let in_sr = in_config.sample_rate;
        let out_sr = out_config.sample_rate;
        let in_ch = in_config.channels as usize;
        let out_ch = out_config.channels as usize;

        telemetry.set_sample_rates(in_sr, out_sr);
        telemetry.reset_underruns();

        // Interleaved stereo f32 ring buffer with plenty of headroom against OS jitter.
        // Actual latency is tightly capped by `prefill_samples` + `max_drift_samples`.
        let rb_cap = ((in_sr as usize).max(48_000) * 2).next_power_of_two();
        let rb = HeapRb::<f32>::new(rb_cap);
        let (prod, cons) = rb.split();

        let prefill_samples = latency.prefill_samples(out_sr);
        let max_drift_samples = latency.max_drift_samples(prefill_samples);

        let input_stream = match in_format {
            SampleFormat::F32 => build_input_stream::<f32>(&in_dev, in_config, in_ch, prod)?,
            SampleFormat::I16 => build_input_stream::<i16>(&in_dev, in_config, in_ch, prod)?,
            SampleFormat::I32 => build_input_stream::<i32>(&in_dev, in_config, in_ch, prod)?,
            SampleFormat::U16 => build_input_stream::<u16>(&in_dev, in_config, in_ch, prod)?,
            other => return Err(format!("Unsupported input sample format: {other:?}")),
        };

        let output_stream = match out_format {
            SampleFormat::F32 => build_output_stream::<f32>(
                &out_dev,
                out_config,
                out_ch,
                in_sr as f64 / out_sr as f64,
                prefill_samples,
                max_drift_samples,
                cons,
                params,
                telemetry,
            )?,
            SampleFormat::I16 => build_output_stream::<i16>(
                &out_dev,
                out_config,
                out_ch,
                in_sr as f64 / out_sr as f64,
                prefill_samples,
                max_drift_samples,
                cons,
                params,
                telemetry,
            )?,
            SampleFormat::I32 => build_output_stream::<i32>(
                &out_dev,
                out_config,
                out_ch,
                in_sr as f64 / out_sr as f64,
                prefill_samples,
                max_drift_samples,
                cons,
                params,
                telemetry,
            )?,
            SampleFormat::U16 => build_output_stream::<u16>(
                &out_dev,
                out_config,
                out_ch,
                in_sr as f64 / out_sr as f64,
                prefill_samples,
                max_drift_samples,
                cons,
                params,
                telemetry,
            )?,
            other => return Err(format!("Unsupported output sample format: {other:?}")),
        };

        input_stream
            .play()
            .map_err(|e| format!("Failed to start input stream: {e}"))?;
        output_stream
            .play()
            .map_err(|e| format!("Failed to start output stream: {e}"))?;

        Ok(Self {
            _input_stream: input_stream,
            _output_stream: output_stream,
        })
    }
}

fn build_input_stream<T>(
    device: &Device,
    config: StreamConfig,
    channels: usize,
    mut prod: ringbuf::HeapProd<f32>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let err_fn = |err| eprintln!("Orbit8D input stream error: {err}");
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                if channels == 0 {
                    return;
                }
                for frame in data.chunks(channels) {
                    let l = f32::from_sample(frame[0]);
                    let r = if channels >= 2 {
                        f32::from_sample(frame[1])
                    } else {
                        l
                    };
                    if prod.occupied_len() + 2 <= prod.capacity().get() {
                        let _ = prod.try_push(l);
                        let _ = prod.try_push(r);
                    }
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| format!("Failed to build input stream: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn build_output_stream<T>(
    device: &Device,
    config: StreamConfig,
    channels: usize,
    ratio: f64,
    prefill_samples: usize,
    max_drift_samples: usize,
    mut cons: ringbuf::HeapCons<f32>,
    params: Arc<AtomicParams>,
    telemetry: Arc<AudioTelemetry>,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let mut dsp = Orbit8dDsp::new(config.sample_rate as f32);
    let mut cur_l = 0.0_f32;
    let mut cur_r = 0.0_f32;
    let mut next_l = 0.0_f32;
    let mut next_r = 0.0_f32;
    let mut frac = 0.0_f64;
    let mut primed = false;

    let err_fn = |err| eprintln!("Orbit8D output stream error: {err}");
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                if channels == 0 {
                    return;
                }
                let snap = params.snapshot();

                if !primed {
                    if cons.occupied_len() < prefill_samples {
                        for s in data.iter_mut() {
                            *s = T::from_sample(0.0);
                        }
                        return;
                    }
                    cur_l = cons.try_pop().unwrap_or(0.0);
                    cur_r = cons.try_pop().unwrap_or(0.0);
                    next_l = cons.try_pop().unwrap_or(cur_l);
                    next_r = cons.try_pop().unwrap_or(cur_r);
                    primed = true;
                }

                // Tightly cap latency drift if the input device runs slightly faster than output.
                if cons.occupied_len() > max_drift_samples {
                    let drop_frames = ((cons.occupied_len() - prefill_samples) / 2) * 2;
                    for _ in 0..drop_frames {
                        let _ = cons.try_pop();
                    }
                }

                for frame in data.chunks_mut(channels) {
                    let in_l = cur_l + (next_l - cur_l) * frac as f32;
                    let in_r = cur_r + (next_r - cur_r) * frac as f32;

                    let (out_l, out_r) = dsp.process(in_l, in_r, &snap);

                    if channels == 1 {
                        frame[0] = T::from_sample(0.5 * (out_l + out_r));
                    } else {
                        frame[0] = T::from_sample(out_l);
                        frame[1] = T::from_sample(out_r);
                        for ch in &mut frame[2..] {
                            *ch = T::from_sample(0.0);
                        }
                    }

                    frac += ratio;
                    while frac >= 1.0 {
                        frac -= 1.0;
                        cur_l = next_l;
                        cur_r = next_r;
                        match (cons.try_pop(), cons.try_pop()) {
                            (Some(l), Some(r)) => {
                                next_l = l;
                                next_r = r;
                            }
                            _ => {
                                next_l *= 0.9;
                                next_r *= 0.9;
                                telemetry.inc_underrun();
                            }
                        }
                    }
                }

                let (pl, pr) = dsp.take_peaks();
                telemetry.set_angle_rad(dsp.angle_rad());
                telemetry.set_energy(dsp.energy());
                telemetry.set_bass_pulse(dsp.bass_pulse());
                telemetry.set_peaks(pl, pr);
                telemetry.set_dynamic_speed_mult(dsp.dynamic_speed_mult());
            },
            err_fn,
            None,
        )
        .map_err(|e| format!("Failed to build output stream: {e}"))
}
