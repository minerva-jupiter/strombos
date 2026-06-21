use nih_plug::prelude::*;
use std::f32::consts::PI;
use std::sync::Arc;

// This is a shortened version of the gain example with most comments removed, check out
// https://github.com/robbert-vdh/nih-plug/blob/master/plugins/examples/gain/src/lib.rs to get
// started

struct Strombos {
    params: Arc<StrombosParams>,
    sample_rate: f32,
    phase: f32,
    breath: f32,
    bite: f32,
    notefreq: f32,
    note_time: u32,
    a0: f32,
    a1: f32,
    a2: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    in1: f32,
    in2: f32,
    out1: f32,
    out2: f32,
}

#[derive(Params)]
struct StrombosParams {
    /// The parameter's ID is used to identify the parameter in the wrappred plugin API. As long as
    /// these IDs remain constant, you can rename and reorder these fields as you wish. The
    /// parameters are exposed to the host in the same order they were defined. In this case, this
    /// gain parameter is stored as linear gain while the values are displayed in decibels.
    #[id = "gain"]
    pub gain: FloatParam,
    #[id = "breath cc"]
    pub breath_cc: IntParam,
    #[id = "bite"]
    pub bite_cc: IntParam,
}

impl Default for Strombos {
    fn default() -> Self {
        Self {
            params: Arc::new(StrombosParams::default()),
            sample_rate: 44100.0,
            phase: 0.0,
            breath: 0.0,
            bite: 0.0,
            notefreq: 440.0,
            note_time: 0,
            a0: 1.0,
            a1: 0.0,
            a2: 0.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            in1: 0.0,
            in2: 0.0,
            out1: 0.0,
            out2: 0.0,
        }
    }
}

impl Default for StrombosParams {
    fn default() -> Self {
        Self {
            // This gain is stored as linear gain. NIH-plug comes with useful conversion functions
            // to treat these kinds of parameters as if we were dealing with decibels. Storing this
            // as decibels is easier to work with, but requires a conversion for every sample.
            gain: FloatParam::new(
                "Gain",
                util::db_to_gain(0.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-30.0),
                    max: util::db_to_gain(30.0),
                    // This makes the range appear as if it was linear when displaying the values as
                    // decibels
                    factor: FloatRange::gain_skew_factor(-30.0, 30.0),
                },
            )
            // Because the gain parameter is stored as linear gain instead of storing the value as
            // decibels, we need logarithmic smoothing
            .with_smoother(SmoothingStyle::Logarithmic(50.0))
            .with_unit(" dB")
            // There are many predefined formatters we can use here. If the gain was stored as
            // decibels instead of as a linear gain value, we could have also used the
            // `.with_step_size(0.1)` function to get internal rounding.
            .with_value_to_string(formatters::v2s_f32_gain_to_db(2))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),

            breath_cc: IntParam::new("breath_cc", 2, IntRange::Linear { min: 0, max: 127 }),
            bite_cc: IntParam::new("bite", 11, IntRange::Linear { min: 0, max: 127 }),
        }
    }
}

impl Strombos {
    fn base_osc(&self) -> f32 {
        const PROPORION: f32 = 0.8;
        let phi = self.phase % 1.0;
        if 0.0 <= phi && phi < 0.5 * PROPORION {
            2.0 / PROPORION * phi
        } else if 0.5 * PROPORION <= phi && phi < 1.0 - 0.5 * PROPORION {
            -2.0 / (1.0 - PROPORION) * phi + (1.0 + PROPORION / (1.0 - PROPORION))
        } else {
            2.0 / PROPORION * phi - 2.0 / PROPORION
        }
    }

    fn osc(&self) -> f32 {
        let cycle: i32 = (self.phase % 3.0 as f32) as i32;
        let amplitudes = [0.25, 1.0, 0.25];
        amplitudes[cycle as usize] * self.base_osc()
    }
    fn update_phase(&mut self) {
        let phase = 3.0 * self.notefreq / self.sample_rate as f32;
        if self.phase + phase > 3.0 {
            self.phase += phase - 3.0;
        } else {
            self.phase += phase;
        }
    }
    fn cutoff(&self) -> f32 {
        // 2.0 * self.notefreq * self.breath * self.bit
        2.0 * self.notefreq * (1.0 + self.breath) * (1.0 + self.bite)
    }
    fn resonance(&self) -> f32 {
        // self.bite
        10.0_f32.powf(1.0 + self.bite)
    }
    fn lowpass(&mut self, sample: f32) -> f32 {
        let cutoff = self.cutoff();
        let resonance = self.resonance();
        let omega = 2.0 * PI * cutoff / self.sample_rate;
        let alpha = (omega.sin()) / (2.0 * resonance);

        self.a0 = 1.0 + alpha;
        self.a1 = -2.0 * omega.cos();
        self.a2 = 1.0 - alpha;
        self.b0 = (1.0 - omega.cos()) / 2.0;
        self.b1 = 1.0 - omega.cos();
        self.b2 = (1.0 - omega.cos()) / 2.0;

        let input = sample;
        let output =
            self.b0 / self.a0 * input + self.b1 / self.a0 * self.in1 + self.b2 / self.a0 * self.in2
                - self.a1 / self.a0 * self.out1
                - self.a2 / self.a0 * self.out2;

        self.in2 = self.in1;
        self.in1 = input;
        self.out2 = self.out1;
        self.out1 = output;

        return output;
    }
}

impl Plugin for Strombos {
    const NAME: &'static str = "Strombos";
    const VENDOR: &'static str = "Minerva_Juppiter";
    const URL: &'static str = env!("CARGO_PKG_HOMEPAGE");
    const EMAIL: &'static str = "strombos@minervajuppiter.net";

    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // The first audio IO layout is used as the default. The other layouts may be selected either
    // explicitly or automatically by the host or the user depending on the plugin API/backend.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),

        aux_input_ports: &[],
        aux_output_ports: &[],

        // Individual ports and the layout as a whole can be named here. By default these names
        // are generated as needed. This layout will be called 'Stereo', while a layout with
        // only one input and output channel would be called 'Mono'.
        names: PortNames::const_default(),
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;

    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    // If the plugin can send or receive SysEx messages, it can define a type to wrap around those
    // messages here. The type implements the `SysExMessage` trait, which allows conversion to and
    // from plain byte buffers.
    type SysExMessage = ();
    // More advanced plugins can use this to run expensive background tasks. See the field's
    // documentation for more information. `()` means that the plugin does not have any background
    // tasks.
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        // Resize buffers and perform other potentially expensive initialization operations here.
        // The `reset()` function is always called right after this function. You can remove this
        // function if you do not need it.
        self.sample_rate = buffer_config.sample_rate as f32;
        true
    }

    fn reset(&mut self) {
        // Reset buffers and envelopes here. This can be called from the audio thread and may not
        // allocate. You can remove this function if you do not need it.
        self.note_time = 0;
        self.phase = 0.0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        while let Some(event) = context.next_event() {
            match event {
                NoteEvent::MidiCC {
                    timing: _,
                    channel: _,
                    cc,
                    value,
                } => {
                    if cc as i32 == self.params.breath_cc.value() {
                        self.breath = value as f32 / 127.0;
                    } else if cc as i32 == self.params.bite_cc.value() {
                        self.bite = value as f32 / 127.0;
                    }
                }
                NoteEvent::NoteOff {
                    timing: _,
                    voice_id: _,
                    channel: _,
                    note: _,
                    velocity: _,
                } => {
                    self.reset();
                }
                NoteEvent::NoteOn {
                    timing: _,
                    voice_id: _,
                    channel: _,
                    note,
                    velocity: _,
                } => {
                    self.notefreq = util::midi_note_to_freq(note);
                }
                _ => {}
            }
        }
        for channel_samples in buffer.iter_samples() {
            // Smoothing is optionally built into the parameters themselves
            let gain = self.params.gain.smoothed.next();
            for sample in channel_samples {
                if self.notefreq == 0.0 {
                    *sample = 0.0;
                } else {
                    *sample =
                        (gain * self.lowpass(self.osc()) * 1000.0 * self.breath).clamp(-1.0, 1.0);
                }
            }
            self.note_time += 1;
            self.update_phase();
        }

        ProcessStatus::Normal
    }
}

impl ClapPlugin for Strombos {
    const CLAP_ID: &'static str = "net.minervajuppiter.strombos";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A short description of your plugin");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;

    // Don't forget to change these features
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Stereo];
}

// impl Vst3Plugin for Strombos {
//     const VST3_CLASS_ID: [u8; 16] = *b"Exactly16Chars!!";

//     // And also don't forget to change these categories
//     const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
//         &[Vst3SubCategory::Fx, Vst3SubCategory::Dynamics];
// }

nih_export_clap!(Strombos);
// nih_export_vst3!(Strombos);
