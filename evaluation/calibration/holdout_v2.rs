//! New validation only. Compiled as a child of corpus for the structural
//! audit and for post-lock measurement. Never staged for search.
use super::*;

// Eleven equal pulses per cell. The index, not the rendering, owns the family.
const CELLS: [&str; 20] = [
    // Pedal. No modal third, sixth or seventh.
    "04130403104",
    "03041041304",
    "01430410304",
    "04031401403",
    "04010341403",
    "01340413041",
    "03401043104",
    "04104301304",
    // Relative. A competing triad shares notes with the tonic.
    "02542051405",
    "05240523104",
    "04251502405",
    "02405241502",
    // Parallel. One exposed third and a borrowed sixth.
    "01450340524",
    "04350145204",
    "05401240514",
    "04051430524",
    // Rival. Tonic and fifth alternate in the bass under one triad.
    "02403420504",
    "04254032402",
    "03420425042",
    "04230542403",
];

pub fn family(i: usize) -> String {
    let (name, start) = match i {
        0..8 => ("pedal", 0),
        8..12 => ("relative", 8),
        12..16 => ("parallel", 12),
        16..20 => ("rival", 16),
        _ => unreachable!(),
    };
    format!("{name}-{}", i - start + 1)
}

pub fn cases() -> Vec<Case> {
    let mut result = Vec::new();
    for family in 0..CELLS.len() {
        let modes = if family < 8 {
            &[None][..]
        } else {
            &[Some(Mode::Major), Some(Mode::Minor)][..]
        };
        for &mode in modes {
            for tonic in 0..12 {
                for short in [true, false] {
                    for layer in [false, true] {
                        result.push(Case {
                            family,
                            tonic,
                            mode,
                            short,
                            layer,
                        });
                    }
                }
            }
        }
    }
    result
}

fn interval(case: Case, d: usize) -> i32 {
    let semitones = case.degree(d);
    if (12..16).contains(&case.family) && d == 5 {
        17 - semitones
    } else {
        semitones
    }
}

fn timing(case: Case) -> (u32, usize) {
    let index = (case.family + 2 * usize::from(case.layer)) % 4;
    let (beats, bpm) = if case.short {
        (11, [86, 96, 120, 165][index])
    } else {
        (22, [120, 132, 144, 165][index])
    };
    let rate = if case.layer { 16000 } else { 11025 };
    let frames = (rate * beats * 60 / bpm) as usize;
    assert_eq!(frames < rate as usize * 8, case.short);
    (rate, frames)
}

pub fn render(case: Case) -> (u32, Vec<f32>) {
    let (rate, frames) = timing(case);
    let mut pcm = vec![0.; frames];
    let c = 48 + case.tonic as i32;
    let k = usize::from(case.layer);
    let patch = (case.family + k) % 4;
    let third = case.degree(2);
    let rival = if case.mode == Some(Mode::Minor) { 2 } else { 5 };
    if case.family < 8 {
        // Hold a continuous bass across attacks in the upper part.
        tone(&mut pcm, rate, c - 12, [0.43, 0.36][k], k, 0);
    }
    for (i, b) in CELLS[case.family].bytes().enumerate() {
        let d = usize::from(b - b'0');
        let part = &mut pcm[i * frames / 11..(i + 1) * frames / 11];
        let play = |out: &mut [f32], note, level, color| tone(out, rate, c + note, level, color, 0);
        let upper = 12 + interval(case, d);
        match case.family {
            0..8 => {
                play(
                    part,
                    upper,
                    [0.23, 0.29, 0.36, 0.44][case.family % 4],
                    patch,
                );
                if case.layer {
                    play(part, 7, 0.17, 2);
                }
            }
            8..12 => {
                // Alternate home / relative chords with the home chord
                // longer by one pulse. Accents and a return to I/i mark home.
                let degree = if i % 2 == 0 { 0 } else { rival };
                let bass = case.degree(degree);
                play(part, bass - 12, if degree == 0 { 0.33 } else { 0.27 }, k);
                for j in [0, 2, 4] {
                    play(part, case.degree(degree + j), 0.15, patch);
                }
                play(part, upper, if d == rival { 0.32 } else { 0.21 }, 3);
            }
            12..16 => {
                play(part, -12, 0.33, k);
                play(part, 7, 0.26, 1);
                play(part, upper, if d == 2 { 0.32 } else { 0.22 }, patch);
            }
            16..20 => {
                // Same level and duration to within one sample. Only the
                // tonic has its third and fifth in the upper voices.
                let (a, b) = part.split_at_mut(part.len() / 2);
                play(a, -12, 0.34, k);
                play(b, -5, 0.34, k);
                for note in [0, third, 7] {
                    play(part, note, 0.18, patch);
                }
                play(part, upper, 0.20, 3);
            }
            _ => unreachable!(),
        }
    }
    let peak = pcm.iter().fold(0_f32, |m, x| m.max(x.abs()));
    assert!(peak.is_finite() && peak > 0.);
    for x in &mut pcm {
        *x *= 0.85 / peak;
    }
    (rate, pcm)
}

// Ignore origin, pitch, octave, pulse duration, sustained repetitions and
// whole-cycle repeats. Compare the defining upper line / chord roots.
fn signature(notes: &[i32], modulus: i32) -> Vec<i32> {
    let delta: Vec<_> = (0..notes.len())
        .map(|i| (notes[(i + 1) % notes.len()] - notes[i]).rem_euclid(modulus))
        .filter(|&d| d != 0)
        .collect();
    let n = delta.len();
    let period = (1..=n)
        .find(|&k| n % k == 0 && (0..n).all(|i| delta[i] == delta[i % k]))
        .unwrap();
    (0..period)
        .map(|i| {
            (0..period)
                .map(|j| delta[(i + j) % period])
                .collect::<Vec<_>>()
        })
        .min()
        .unwrap()
}

// Metadata only. Never synthesize or score validation PCM during the audit.
pub fn audit() {
    assert_eq!(
        signature(&[0, 4, 7], 12),
        signature(&[9, 9, 0, 5, 9, 0, 5], 12)
    );
    let mut seen = BTreeMap::new();
    for case in super::cases(false).into_iter().chain(super::cases(true)) {
        let d = digits(case.cell());
        seen.insert((7, signature(&d.map(|d| d as i32), 7)), case.family);
        seen.insert((12, signature(&d.map(|d| case.degree(d)), 12)), case.family);
    }
    let validation = cases();
    assert_eq!(validation.len(), 1536);
    let mut counts = [[0; 2]; CELLS.len()];
    for case in validation {
        timing(case);
        counts[case.family][usize::from(case.short)] += 1;
        let d: Vec<_> = CELLS[case.family]
            .bytes()
            .map(|b| i32::from(b - b'0'))
            .collect();
        assert_eq!(d.len(), 11);
        assert!(d.iter().all(|n| (0..7).contains(n)) && d.contains(&0) && d.contains(&4));
        if case.family < 8 {
            assert!(case.mode.is_none() && d.iter().all(|n| [0, 1, 3, 4].contains(n)));
        } else {
            assert!(case.mode.is_some() && d.contains(&2) && d.contains(&5));
        }
        if (12..16).contains(&case.family) {
            assert_eq!(d.iter().filter(|&&x| x == 2).count(), 1);
        }
        let chromatic: Vec<_> = d.iter().map(|&n| interval(case, n as usize)).collect();
        for (m, notes) in [(7, &d), (12, &chromatic)] {
            let sig = signature(notes, m);
            // All v1 exercises have <=8 events and all theory checks <=6.
            // Eleven non-repeating changes rule out a rotation of any of them.
            assert_eq!(sig.len(), 11, "shorter period in {}", family(case.family));
            let id = FAMILIES + case.family;
            let owner = seen.entry((m, sig)).or_insert(id);
            assert_eq!(*owner, id, "overlap in {}", family(case.family));
        }
    }
    for (i, by_length) in counts.iter().enumerate() {
        assert_eq!(*by_length, [if i < 8 { 24 } else { 48 }; 2]);
    }
}
