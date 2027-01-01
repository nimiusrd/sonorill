//! Original 13-pulse upper voices. Adjacent entries are distinct families.
//! Even indices train; odd indices are reserved. No samples or score files.
use super::*;

const CELLS: [&str; 28] = [
    "0143434143043",
    "0134041341034",
    "0430410414134",
    "0303043143031",
    "0313140130431",
    "0134314304103",
    "0104304040103",
    "0313030404143",
    "0404101034313",
    "0130434041031",
    "0430404031431",
    "0101403403413",
    "0243012541435",
    "0534101423512",
    "0534521042341",
    "0135424042531",
    "0134152540203",
    "0543201351254",
    "0525412531034",
    "0323454210514",
    "0304031401304",
    "0401301031343",
    "0143430410404",
    "0413104310341",
    "0340431301341",
    "0303430401414",
    "0343034014104",
    "0310341043014",
];

#[derive(Clone, Copy)]
pub struct Exercise {
    pub case: Case,
    pub variant: usize,
}

pub fn cases(reserved: bool) -> Vec<Exercise> {
    let mut out = Vec::new();
    for family in (usize::from(reserved)..CELLS.len()).step_by(2) {
        let modes = if family < 24 {
            &[Some(Mode::Major), Some(Mode::Minor)][..]
        } else {
            &[None][..]
        };
        for &mode in modes {
            for tonic in 0..12 {
                for short in [true, false] {
                    for variant in 0..if family < 12 { 48 } else { 2 } {
                        out.push(Exercise {
                            case: Case {
                                family,
                                tonic,
                                mode,
                                short,
                                layer: false,
                            },
                            variant,
                        });
                    }
                }
            }
        }
    }
    out
}

impl Exercise {
    pub fn family(self) -> String {
        let i = self.case.family;
        let kind = match i {
            0..12 => "parallel",
            12..20 => "relative",
            20..24 => "harmonic",
            24..28 => "open",
            _ => unreachable!(),
        };
        format!("{kind}-{i:02}")
    }

    pub fn id(self) -> String {
        let c = self.case;
        let mode = c
            .mode
            .map_or("root", |m| if m == Mode::Major { "M" } else { "m" });
        let length = if c.short { "short" } else { "long" };
        format!(
            "{}/{}/{mode}/{length}/{}",
            self.family(),
            c.tonic,
            self.variant
        )
    }

    // The five factors use separate digits. Changing a factor cannot
    // change the bass, carrier, timing, phase, or another factor.
    fn factors(self) -> (usize, usize, usize, usize, usize) {
        let v = self.variant;
        (v % 2, v / 2 % 2, v / 4 % 2, v / 8 % 3, v / 24)
    }

    fn timing(self) -> (u32, usize) {
        let c = self.case;
        let i = c.family / 2;
        let rate = [11025, 16000][i % 2];
        let (beats, bpm) = if c.short {
            (13, [100, 120, 144, 156][i % 4])
        } else {
            (26, [132, 156, 180, 195][i % 4])
        };
        let frames = (rate * beats * 60 / bpm) as usize;
        assert_eq!(frames < rate as usize * 8, c.short);
        (rate, frames)
    }

    pub fn render(self) -> (u32, Vec<f32>) {
        let c = self.case;
        let (rate, frames) = self.timing();
        let mut out = vec![0.; frames];
        let root = 48 + c.tonic as i32;
        let shift = (Random(0x5472_6961_645f_3133 ^ c.family as u64).next() % 13) as usize;
        let pattern = CELLS[c.family];
        assert_eq!(pattern.len(), 13);
        let style = c.family / 2;
        let color = style % 4;
        let minor = c.mode == Some(Mode::Minor);
        let (count, strength, octave, sixth, seventh) = self.factors();
        for (i, b) in pattern.bytes().enumerate() {
            let part = &mut out[i * frames / 13..(i + 1) * frames / 13];
            let mut play = |pitch, level, patch| tone(part, rate, root + pitch, level, patch, 0);
            let j = (i + shift) % 13;
            let d = usize::from(b - b'0');
            let high = 12 + c.degree(d);
            match c.family {
                0..12 => {
                    play(-12, 0.30, (style / 2) % 2);
                    play(7, 0.24, [0, 1, 3][style % 3]);
                    play(high, 0.19, color);
                    if j == 1 || (count == 1 && matches!(j, 4 | 9)) {
                        play(
                            c.degree(2) + 12 * octave as i32,
                            [0.16, 0.37][strength],
                            color,
                        );
                    }
                    if sixth != 0 && matches!(j, 5 | 11) {
                        play(if minor { 21 } else { 20 }, [0., 0.17, 0.36][sixth], color);
                    }
                    if seventh == 1 && j == 7 {
                        play(10, 0.23, 1);
                    }
                }
                12..20 => {
                    // Seven pulses of home and six of the relative triad.
                    let home = (i * [1, 2, 3, 5][style % 4]) % 13 < 7;
                    let degree = if home {
                        0
                    } else if minor {
                        2
                    } else {
                        5
                    };
                    play(
                        c.degree(degree) - 12,
                        if home { 0.35 } else { 0.26 },
                        self.variant,
                    );
                    for k in [0, 2, 4] {
                        play(c.degree(degree + k), 0.16, color);
                    }
                    play(high, [0.18, 0.29][self.variant], 1);
                }
                _ => {
                    // Patch 2 has a 0.43 fifth harmonic. It is not an
                    // independent third. In the last four families there
                    // is no modal label, even if the estimator picks one.
                    play(-12, [0.31, 0.42][self.variant], 2);
                    play(7, 0.23, 0);
                    play(high, 0.2, color);
                    if c.family < 24 && matches!(j, 1 | 4 | 9) {
                        play(c.degree(2), 0.26, 1);
                    }
                }
            }
        }
        let peak = out.iter().fold(0_f32, |m, x| m.max(x.abs()));
        assert!(peak.is_finite() && peak > 0.);
        for x in &mut out {
            *x *= 0.85 / peak;
        }
        (rate, out)
    }
}

// Reject any repeated note across a seam, shorter period or collision.
// 13 is prime, so there can only be 1 or 13 distinct rotations. Older
// families have at most 8 (v1) or exactly 11 (v2 audit) changes per period.
fn signature(notes: &[i32], modulus: i32) -> Vec<i32> {
    assert_eq!(notes.len(), 13);
    let delta: Vec<_> = (0..13)
        .map(|i| (notes[(i + 1) % 13] - notes[i]).rem_euclid(modulus))
        .collect();
    assert!(!delta.contains(&0));
    assert!(delta.iter().any(|&x| x != delta[0]));
    (0..13)
        .map(|i| {
            let mut v = delta.clone();
            v.rotate_left(i);
            v
        })
        .min()
        .unwrap()
}

// Symbolic only. Never call render in the split audit.
pub fn audit() {
    let mut signatures = BTreeMap::new();
    for (i, cell) in CELLS.iter().enumerate() {
        let d: Vec<_> = cell.bytes().map(|b| i32::from(b - b'0')).collect();
        if !(12..20).contains(&i) {
            assert!(d.iter().all(|n| [0, 1, 3, 4].contains(n)));
        }
        for scale in [[0, 2, 4, 5, 7, 9, 11], [0, 2, 3, 5, 7, 8, 10]] {
            let chromatic: Vec<_> = d.iter().map(|&x| scale[x as usize]).collect();
            for (m, notes) in [(7, &d), (12, &chromatic)] {
                let entry = signatures.entry((m, signature(notes, m))).or_insert(i);
                assert_eq!(*entry, i);
            }
        }
    }
    for reserved in [false, true] {
        let mut ids = BTreeSet::new();
        let mut grid = BTreeSet::new();
        for x in cases(reserved) {
            x.timing();
            assert_eq!(x.case.family % 2, usize::from(reserved));
            assert_eq!(x.case.mode.is_none(), x.case.family >= 24);
            assert!(ids.insert(x.id()));
            if x.case.family < 12 {
                grid.insert(x.factors());
            }
        }
        assert_eq!(ids.len(), 14496);
        assert_eq!(grid.len(), 48);
    }
}
