use crate::dsp::effects::{Delay, Distortion, EffectChain, Reverb};
use crate::dsp::filter::BiquadFilter;
use crate::synth::guitar::Guitar;
use crate::synth::instrument::Instrument;

/// Electric guitar built on the Karplus-Strong acoustic guitar model.
///
/// Adds single-coil pickup simulation (peaking EQ at 2.5kHz) and a
/// default distortion + delay + reverb effect chain. The acoustic body
/// resonance is bypassed by mixing with `body_mix = 0`.
pub struct ElectricGuitar {
    guitar: Guitar,
    pickup: BiquadFilter,
    effect_chain: EffectChain,
    sample_rate: f32,
}

impl ElectricGuitar {
    pub fn new(sample_rate: f32) -> Self {
        // Single-coil pickup simulation: peaking EQ at 2.5kHz, Q=2, +6dB
        let pickup = BiquadFilter::new_peaking(2500.0, 2.0, 6.0, sample_rate);

        // Default electric guitar effects
        let mut effect_chain = EffectChain::new();
        effect_chain.distortion = Some(Distortion::new(8.0, 0.6, 0.8));
        effect_chain.delay = Some(Delay::new(0.3, 0.3, 0.2, sample_rate));
        effect_chain.reverb = Some(Reverb::new(1.5, 0.2, sample_rate));

        Self {
            guitar: Guitar::new(sample_rate),
            pickup,
            effect_chain,
            sample_rate,
        }
    }
}

impl Instrument for ElectricGuitar {
    fn note_on(&mut self, note: u8, velocity: f32) {
        self.guitar.note_on(note, velocity);
    }

    fn note_off(&mut self, note: u8) {
        self.guitar.note_off(note);
    }

    fn process(&mut self) -> f32 {
        // Get the raw guitar output (includes acoustic body)
        let raw = self.guitar.process();

        // Pickup coloring
        let pickup_out = self.pickup.process(raw);

        // Effect chain (distortion, delay, reverb)
        let output = self.effect_chain.process(pickup_out);

        output.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Electric Guitar"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.guitar.set_sample_rate(rate);
        self.pickup.set_params(2500.0, 2.0, rate);
    }
}
