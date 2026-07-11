//! C1 gate failure diagnosis: is the REALIZED inharmonicity/damping of the
//! rendered waveguide actually controlled by the B / b2 parameters?

use phys_calib::param_space::{decode, to_note_params};
use phys_measure::partials::analyze_note;
use phys_piano::piano::{params_for_note, render_note_raw};

const SELF_TEST_TRUTH: [f64; 10] = [0.42, 0.63, 0.55, 0.47, 0.58, 0.62, 0.6, 0.44, 0.52, 0.7];

fn main() {
    let table_f0 = params_for_note(60).string_params.fundamental_hz;
    let truth = decode(&SELF_TEST_TRUTH);

    println!("param B sweep (all else at truth):");
    for b in [1.2e-4, 3e-4, 1.05e-3, 3e-3] {
        let mut phys = truth;
        phys[3] = b;
        let (params, gain) = to_note_params(&phys, 60, table_f0);
        let mut buf = render_note_raw(60, 64, 10.0, 0.0, 44_100.0, &params);
        for s in &mut buf {
            *s *= gain;
        }
        let a = analyze_note(&buf, 44_100.0, 60, 64).unwrap();
        let hi = a.partials.iter().map(|p| p.index).max().unwrap_or(0);
        println!(
            "  param B = {b:.3e} → measured B = {:.3e}  ({} partials, max n={hi})",
            a.b_coefficient,
            a.partials.len()
        );
    }

    // Raw spectrum: how much energy actually sits at each partial slot?
    {
        let (params, gain) = to_note_params(&truth, 60, table_f0);
        let mut buf = render_note_raw(60, 64, 10.0, 0.0, 44_100.0, &params);
        for s in &mut buf {
            *s *= gain;
        }
        let a = analyze_note(&buf, 44_100.0, 60, 64).unwrap();
        println!("truth render, measured partials (rel dB):");
        for p in phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60)
            .unwrap()
            .peaks
        {
            println!(
                "  n={:<2} f={:>8.1} Hz mag={:>7.1} dB",
                p.index, p.freq_hz, p.mag_db
            );
        }
        println!("  (analyze_note kept {} partials)", a.partials.len());
    }

    // Velocity + stiffness sweep: is the dullness velocity-dependent?
    for (label, stiffness, vel) in [
        ("table K, pp", 5.2e8, 16u8),
        ("table K, mf", 5.2e8, 64),
        ("table K, ff", 5.2e8, 111),
        ("truth K, ff", truth[0], 111),
        ("10x K,  mf", 5.2e9, 64),
    ] {
        let mut phys = truth;
        phys[0] = stiffness;
        let (params, gain) = to_note_params(&phys, 60, table_f0);
        let mut buf = render_note_raw(60, vel, 10.0, 0.0, 44_100.0, &params);
        for s in &mut buf {
            *s *= gain;
        }
        match phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60) {
            Ok(est) => {
                let strong = est
                    .peaks
                    .iter()
                    .filter(|p| p.mag_db > est.peaks[0].mag_db - 60.0)
                    .count();
                println!(
                    "  {label}: {} peaks ({} within 60dB), max n={}",
                    est.peaks.len(),
                    strong,
                    est.peaks.iter().map(|p| p.index).max().unwrap_or(0)
                );
            }
            Err(e) => println!("  {label}: analysis failed: {e}"),
        }
    }

    // Impulse-excited bare string: bypasses the hammer entirely. If this
    // is spectrally rich, the hammer force waveform is the bottleneck; if
    // it is equally dull, the injection mapping itself is broken.
    {
        use phys_piano::string_model::{StiffString, StringParams};
        let sp = StringParams::new(table_f0, 1.05e-3, 0.37, 5.6e-10);
        let mut string = StiffString::new(sp, 44_100.0, 0.1195);
        let n = (5.0 * 44_100.0) as usize;
        let buf: Vec<f64> = (0..n)
            .map(|i| string.process_one(if i == 0 { 100.0 } else { 0.0 }))
            .collect();
        match phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60) {
            Ok(est) => {
                println!("impulse-excited bare string:");
                for p in est.peaks.iter().take(12) {
                    println!("  n={:<2} mag={:>7.1} dB", p.index, p.mag_db);
                }
                println!("  total peaks: {}", est.peaks.len());
            }
            Err(e) => println!("impulse string analysis failed: {e}"),
        }
    }

    // Strike ratio → comb notch mapping (empirical geometry check).
    {
        use phys_piano::string_model::{StiffString, StringParams};
        for ratio in [0.0625, 0.1, 0.125, 0.1665, 0.25] {
            let sp = StringParams::new(table_f0, 1.05e-3, 0.37, 5.6e-10);
            let mut string = StiffString::new(sp, 44_100.0, ratio);
            let buf: Vec<f64> = (0..(5.0 * 44_100.0) as usize)
                .map(|i| string.process_one(if i == 0 { 100.0 } else { 0.0 }))
                .collect();
            let est = phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60).unwrap();
            let mag = |n: usize| {
                est.peaks
                    .iter()
                    .find(|p| p.index == n)
                    .map(|p| p.mag_db)
                    .unwrap_or(-120.0)
            };
            let notch = (2..=14)
                .min_by(|&a, &b| {
                    let dip = |n: usize| mag(n) - (mag(n - 1) + mag(n + 1)) / 2.0;
                    dip(a).total_cmp(&dip(b))
                })
                .unwrap();
            println!(
                "  strike_ratio {ratio}: deepest notch at n={notch} (expect ~{:.1})",
                1.0 / ratio
            );
        }
    }

    // Hammer force waveform: contact duration is the spectral bandwidth
    // limit (τ ms contact ≈ 1/τ kHz lowpass on everything downstream).
    {
        use phys_piano::hammer::{Hammer, HammerParams};
        use phys_piano::string_model::{StiffString, StringParams};
        for vel in [16u8, 64, 111] {
            let hp = HammerParams::for_midi_note(60);
            let mut hammer = Hammer::new(hp, 44_100.0);
            let sp = StringParams::new(table_f0, 1.05e-3, 0.37, 5.6e-10);
            let mut string = StiffString::new(sp, 44_100.0, hp.strike_ratio);
            hammer.strike(vel);
            let mut first = None;
            let mut last = 0usize;
            let mut peak_force = 0.0f64;
            for i in 0..4410 {
                let y = string.displacement_at_strike();
                let f = hammer.process_one(y);
                string.process_one(f);
                if f > 0.0 {
                    first.get_or_insert(i);
                    last = i;
                    peak_force = peak_force.max(f);
                }
            }
            let contact_ms = first.map(|f0| (last - f0 + 1) as f64 / 44.1).unwrap_or(0.0);
            println!(
                "  vel {vel}: contact {contact_ms:.2} ms, peak force {peak_force:.1} N (cap = 20 ms)"
            );
        }

        // Force waveform spectrum at vel 64: how much drive exists at each
        // partial frequency BEFORE injection geometry gets involved?
        let hp = HammerParams::for_midi_note(60);
        let mut hammer = Hammer::new(hp, 44_100.0);
        let sp = StringParams::new(table_f0, 1.05e-3, 0.37, 5.6e-10);
        let mut string = StiffString::new(sp, 44_100.0, hp.strike_ratio);
        hammer.strike(64);
        let force: Vec<f64> = (0..4096)
            .map(|_| {
                let y = string.displacement_at_strike();
                let f = hammer.process_one(y);
                string.process_one(f);
                f
            })
            .collect();
        // Plain DFT magnitude at partial frequencies (short signal, direct).
        println!("  force spectrum rel n=1 (vel 64):");
        let dft_mag = |freq: f64| -> f64 {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &f) in force.iter().enumerate() {
                let ph = 2.0 * std::f64::consts::PI * freq * i as f64 / 44_100.0;
                re += f * ph.cos();
                im -= f * ph.sin();
            }
            (re * re + im * im).sqrt()
        };
        let ref_mag = dft_mag(table_f0);
        for n in [2usize, 3, 5, 8, 12, 16] {
            let m = dft_mag(n as f64 * table_f0);
            println!("    n={n:<2}: {:.1} dB", 20.0 * (m / ref_mag).log10());
        }
    }

    // Stage isolation: CoupledStrings alone vs full PianoModel render.
    {
        use phys_piano::coupled_strings::CoupledStrings;
        let (params, _) = to_note_params(&truth, 60, table_f0);
        let mut cs = CoupledStrings::new(&params, 44_100.0);
        cs.note_on(64);
        let buf: Vec<f64> = (0..(5.0 * 44_100.0) as usize)
            .map(|_| cs.process_one())
            .collect();
        println!("CoupledStrings alone (vel 64):");
        match phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60) {
            Ok(est) => {
                for p in est.peaks.iter().take(8) {
                    println!("  n={:<2} mag={:>7.1} dB", p.index, p.mag_db);
                }
                println!("  total peaks: {}", est.peaks.len());
            }
            Err(e) => println!("  failed: {e}"),
        }
    }

    println!("param b2 sweep (all else at truth):");
    for b2 in [5.6e-10, 5e-9, 2.4e-8] {
        let mut phys = truth;
        phys[5] = b2;
        let (params, gain) = to_note_params(&phys, 60, table_f0);
        let mut buf = render_note_raw(60, 64, 10.0, 0.0, 44_100.0, &params);
        for s in &mut buf {
            *s *= gain;
        }
        let a = analyze_note(&buf, 44_100.0, 60, 64).unwrap();
        let t60 = |n: usize| {
            a.partials
                .iter()
                .find(|p| p.index == n)
                .map(|p| p.t60_prompt)
                .unwrap_or(f64::NAN)
        };
        println!(
            "  param b2 = {b2:.2e} → T60(n=1) {:.2}s, T60(n=5) {:.2}s, T60(n=10) {:.2}s",
            t60(1),
            t60(5),
            t60(10)
        );
    }
}
