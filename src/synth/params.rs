use crate::sequencer::track::InstrumentType;
use crate::synth::instrument::ParamDescriptor;

/// Dummy sample rate for creating temporary instrument instances.
/// Only used to query params(), never for actual audio.
const PARAM_QUERY_RATE: f32 = 44100.0;

/// Return default parameter descriptors for a given instrument type.
///
/// For most instruments, this creates a temporary instance and calls its
/// `params()` method — the instrument itself is the single source of truth.
///
/// For resource-dependent variants (Sampler, AudioFile, Graph), we return
/// empty since they require external files/definitions to instantiate.
pub fn default_params(inst_type: &InstrumentType) -> Vec<ParamDescriptor> {
    use crate::synth::acoustic_guitar::AcousticGuitar;
    use crate::synth::bass_guitar::BassGuitar;
    use crate::synth::bowed_string::BowedStringEnsemble;
    use crate::synth::drums::DrumKit;
    use crate::synth::electric_guitar::ElectricGuitar;
    use crate::synth::instrument::Instrument;
    use crate::synth::piano::Piano;
    use crate::synth::synth_lead::SynthLead;
    use crate::synth::synth_pad::SynthPad;
    use crate::synth::water_drop::WaterDrop;
    use crate::synth::nature::wind::Wind;

    let inst: Option<Box<dyn Instrument>> = match inst_type {
        InstrumentType::Guitar | InstrumentType::AcousticGuitar => {
            Some(Box::new(AcousticGuitar::new(PARAM_QUERY_RATE)))
        }
        InstrumentType::KsGuitar => {
            Some(Box::new(crate::synth::ks_guitar::KsGuitar::new(PARAM_QUERY_RATE)))
        }
        InstrumentType::Piano => Some(Box::new(Piano::new(PARAM_QUERY_RATE))),
        InstrumentType::Drums => Some(Box::new(DrumKit::new(PARAM_QUERY_RATE))),
        InstrumentType::WaterDrop => Some(Box::new(WaterDrop::new(PARAM_QUERY_RATE))),
        InstrumentType::Wind => Some(Box::new(Wind::new(PARAM_QUERY_RATE))),
        InstrumentType::SynthLead => Some(Box::new(SynthLead::lead(PARAM_QUERY_RATE))),
        InstrumentType::SynthBass => Some(Box::new(SynthLead::bass(PARAM_QUERY_RATE))),
        InstrumentType::SynthPad => Some(Box::new(SynthPad::new(PARAM_QUERY_RATE))),
        InstrumentType::SynthChip => Some(Box::new(SynthLead::chiptune(PARAM_QUERY_RATE))),
        InstrumentType::ElectricGuitar => {
            Some(Box::new(ElectricGuitar::new(PARAM_QUERY_RATE)))
        }
        InstrumentType::BassGuitar => Some(Box::new(BassGuitar::new(PARAM_QUERY_RATE))),
        InstrumentType::Violin => {
            Some(Box::new(BowedStringEnsemble::new(PARAM_QUERY_RATE)))
        }
        InstrumentType::PhysPiano => {
            use crate::synth::phys_piano_instrument::PhysPianoInstrument;
            Some(Box::new(PhysPianoInstrument::new(PARAM_QUERY_RATE)))
        }
        InstrumentType::SalamanderPiano(path) => {
            use crate::synth::salamander_piano::SalamanderPiano;
            Some(Box::new(SalamanderPiano::new(path, PARAM_QUERY_RATE)))
        }
        // Resource-dependent: cannot instantiate without external files
        InstrumentType::Sampler(_) | InstrumentType::AudioFile(_) => None,
        // Graph: params are per-definition, no generic default
        InstrumentType::Graph(_) => None,
        // Nature instruments: no editable params
        _ => None,
    };

    inst.map(|i| i.params()).unwrap_or_default()
}
