use crate::sequencer::track::InstrumentType;
use crate::synth::instrument::ParamDescriptor;

/// Return default parameter descriptors for a given instrument type
/// without requiring an instrument instance.
pub fn default_params(inst_type: &InstrumentType) -> Vec<ParamDescriptor> {
    match inst_type {
        InstrumentType::Guitar | InstrumentType::AcousticGuitar => vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.0, default: 0.5, value: 0.5,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "feedback", name: "Feedback",
                min: 0.990, max: 0.9999, default: 0.9997, value: 0.9997,
                unit: "", step: 0.0001,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "body_mix", name: "Body Mix",
                min: 0.0, max: 1.0, default: 1.0, value: 1.0,
                unit: "", step: 0.01,
            },
        ],
        InstrumentType::Piano => vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.0, default: 0.40, value: 0.40,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                unit: "", step: 0.01,
            },
        ],
        InstrumentType::SynthLead | InstrumentType::SynthBass
        | InstrumentType::SynthChip => vec![
            ParamDescriptor {
                id: "detune_cents", name: "Detune",
                min: 0.0, max: 50.0, default: 8.0, value: 8.0,
                unit: "cents", step: 0.5,
            },
            ParamDescriptor {
                id: "filter_cutoff", name: "Filter Cutoff",
                min: 100.0, max: 12000.0, default: 3000.0, value: 3000.0,
                unit: "Hz", step: 50.0,
            },
            ParamDescriptor {
                id: "filter_q", name: "Filter Q",
                min: 0.1, max: 10.0, default: 0.707, value: 0.707,
                unit: "", step: 0.1,
            },
            ParamDescriptor {
                id: "adsr_a", name: "Attack",
                min: 0.001, max: 2.0, default: 0.01, value: 0.01,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "adsr_d", name: "Decay",
                min: 0.001, max: 2.0, default: 0.1, value: 0.1,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "adsr_s", name: "Sustain",
                min: 0.0, max: 1.0, default: 0.7, value: 0.7,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "adsr_r", name: "Release",
                min: 0.01, max: 5.0, default: 0.3, value: 0.3,
                unit: "s", step: 0.01,
            },
        ],
        InstrumentType::SynthPad => vec![
            ParamDescriptor {
                id: "unison_voices", name: "Unison Voices",
                min: 1.0, max: 7.0, default: 7.0, value: 7.0,
                unit: "", step: 2.0,
            },
            ParamDescriptor {
                id: "detune_spread", name: "Detune Spread",
                min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "stereo_width", name: "Stereo Width",
                min: 0.0, max: 1.0, default: 0.7, value: 0.7,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "sub_level", name: "Sub Level",
                min: 0.0, max: 1.0, default: 0.3, value: 0.3,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "filter_cutoff", name: "Filter Cutoff",
                min: 20.0, max: 12000.0, default: 800.0, value: 800.0,
                unit: "Hz", step: 50.0,
            },
            ParamDescriptor {
                id: "filter_q", name: "Filter Q",
                min: 0.1, max: 10.0, default: 0.707, value: 0.707,
                unit: "", step: 0.1,
            },
            ParamDescriptor {
                id: "filter_env_amount", name: "Filter Env Amount",
                min: 0.0, max: 8000.0, default: 3000.0, value: 3000.0,
                unit: "Hz", step: 100.0,
            },
            ParamDescriptor {
                id: "amp_a", name: "Amp Attack",
                min: 0.01, max: 4.0, default: 0.4, value: 0.4,
                unit: "s", step: 0.05,
            },
            ParamDescriptor {
                id: "amp_d", name: "Amp Decay",
                min: 0.01, max: 4.0, default: 0.3, value: 0.3,
                unit: "s", step: 0.05,
            },
            ParamDescriptor {
                id: "amp_s", name: "Amp Sustain",
                min: 0.0, max: 1.0, default: 0.7, value: 0.7,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "amp_r", name: "Amp Release",
                min: 0.05, max: 8.0, default: 1.5, value: 1.5,
                unit: "s", step: 0.1,
            },
            ParamDescriptor {
                id: "lfo_rate", name: "LFO Rate",
                min: 0.01, max: 10.0, default: 0.3, value: 0.3,
                unit: "Hz", step: 0.05,
            },
            ParamDescriptor {
                id: "lfo_depth", name: "LFO Depth",
                min: 0.0, max: 4000.0, default: 0.0, value: 0.0,
                unit: "", step: 10.0,
            },
            ParamDescriptor {
                id: "chorus_mix", name: "Chorus Mix",
                min: 0.0, max: 1.0, default: 0.35, value: 0.35,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "delay_time", name: "Delay Time",
                min: 0.05, max: 1.0, default: 0.4, value: 0.4,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "delay_feedback", name: "Delay Feedback",
                min: 0.0, max: 0.9, default: 0.3, value: 0.3,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "delay_mix", name: "Delay Mix",
                min: 0.0, max: 1.0, default: 0.15, value: 0.15,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "reverb_decay", name: "Reverb Decay",
                min: 0.1, max: 8.0, default: 3.0, value: 3.0,
                unit: "s", step: 0.1,
            },
            ParamDescriptor {
                id: "reverb_mix", name: "Reverb Mix",
                min: 0.0, max: 1.0, default: 0.25, value: 0.25,
                unit: "", step: 0.05,
            },
        ],
        InstrumentType::BassGuitar => vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.0, default: 0.5, value: 0.5,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "feedback", name: "Feedback",
                min: 0.999, max: 0.99999, default: 0.99985, value: 0.99985,
                unit: "", step: 0.00001,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "body_mix", name: "Body Mix",
                min: 0.0, max: 1.0, default: 0.8, value: 0.8,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "style", name: "Pluck Style",
                min: 0.0, max: 2.0, default: 0.0, value: 0.0,
                unit: "", step: 1.0,
            },
        ],
        InstrumentType::ElectricGuitar => {
            let mut params = default_params(&InstrumentType::Guitar);
            // Override body_mix default to 0.0 for electric
            if let Some(bm) = params.iter_mut().find(|p| p.id == "body_mix") {
                bm.default = 0.0;
                bm.value = 0.0;
            }
            params.extend(vec![
                ParamDescriptor {
                    id: "amp_preset", name: "Amp Preset",
                    min: 0.0, max: 3.0, default: 1.0, value: 1.0,
                    unit: "", step: 1.0,
                },
                ParamDescriptor {
                    id: "drive", name: "Drive",
                    min: 1.0, max: 20.0, default: 5.0, value: 5.0,
                    unit: "", step: 0.5,
                },
                ParamDescriptor {
                    id: "bass", name: "Bass",
                    min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                    unit: "", step: 0.01,
                },
                ParamDescriptor {
                    id: "mid", name: "Mid",
                    min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                    unit: "", step: 0.01,
                },
                ParamDescriptor {
                    id: "treble", name: "Treble",
                    min: 0.0, max: 1.0, default: 0.5, value: 0.5,
                    unit: "", step: 0.01,
                },
                ParamDescriptor {
                    id: "delay_time", name: "Delay Time",
                    min: 0.05, max: 1.0, default: 0.35, value: 0.35,
                    unit: "s", step: 0.01,
                },
                ParamDescriptor {
                    id: "delay_feedback", name: "Delay Feedback",
                    min: 0.0, max: 0.9, default: 0.25, value: 0.25,
                    unit: "", step: 0.01,
                },
                ParamDescriptor {
                    id: "reverb_decay", name: "Reverb Decay",
                    min: 0.1, max: 5.0, default: 1.2, value: 1.2,
                    unit: "s", step: 0.1,
                },
                ParamDescriptor {
                    id: "reverb_mix", name: "Reverb Mix",
                    min: 0.0, max: 1.0, default: 0.15, value: 0.15,
                    unit: "", step: 0.01,
                },
            ]);
            params
        }
        InstrumentType::Violin => vec![
            ParamDescriptor {
                id: "gain", name: "Gain",
                min: 0.05, max: 1.0, default: 0.25, value: 0.25,
                unit: "", step: 0.01,
            },
        ],
        // Instruments without editable params
        _ => Vec::new(),
    }
}
