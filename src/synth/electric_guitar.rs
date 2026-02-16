use crate::dsp::effects::{Delay, Distortion, EffectChain, Reverb};
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::synth::guitar::Guitar;
use crate::synth::instrument::Instrument;

/// Electric guitar built on the Karplus-Strong acoustic guitar model.
///
/// Key differences from acoustic:
/// - Solid body (body_mix = 0) — no acoustic body resonance
/// - Single-coil pickup: resonant peak at ~2.5 kHz + presence boost
/// - Cabinet simulation: LP roll-off above 5 kHz (speakers don't go higher)
/// - Default effects: distortion → delay → reverb
pub struct ElectricGuitar {
    guitar: Guitar,
    pickup: BiquadFilter,
    cabinet: BiquadFilter,
    effect_chain: EffectChain,
    sample_rate: f32,
}

impl ElectricGuitar {
    pub fn new(sample_rate: f32) -> Self {
        let mut guitar = Guitar::new(sample_rate);
        // Solid body: bypass acoustic body resonance entirely
        guitar.body_mix = 0.0;

        // Single-coil pickup: resonant peak at 2.5 kHz (Q=1.5, +8dB)
        let pickup = BiquadFilter::new_peaking(2500.0, 1.5, 8.0, sample_rate);

        // Cabinet simulation: LP at 5 kHz removes fizzy highs
        let cabinet = BiquadFilter::new(FilterType::LowPass, 5000.0, 0.707, sample_rate);

        // Electric guitar effects: moderate distortion + delay + reverb
        let mut effect_chain = EffectChain::new();
        effect_chain.distortion = Some(Distortion::new(6.0, 0.7, 0.9));
        effect_chain.delay = Some(Delay::new(0.35, 0.25, 0.15, sample_rate));
        effect_chain.reverb = Some(Reverb::new(1.2, 0.15, sample_rate));

        Self {
            guitar,
            pickup,
            cabinet,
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
        // Dry string output (no acoustic body)
        let raw = self.guitar.process();

        // Pickup coloring — resonant mid-boost
        let pickup_out = self.pickup.process(raw);

        // Cabinet — roll off fizzy highs
        let cab_out = self.cabinet.process(pickup_out);

        // Effect chain: distortion → delay → reverb
        let output = self.effect_chain.process(cab_out);

        output.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Electric Guitar"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.guitar.set_sample_rate(rate);
        self.pickup.set_params(2500.0, 1.5, rate);
        self.cabinet.set_params(5000.0, 0.707, rate);
    }
}
