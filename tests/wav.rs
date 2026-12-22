use sonorill::{Analyzer, Error, analyze_wav};
use std::io::{BufReader, Write};
use std::process::{Command, Stdio};

fn chunk(id: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
    let mut result = id.to_vec();
    result.extend((bytes.len() as u32).to_le_bytes());
    result.extend(bytes);
    if bytes.len() % 2 == 1 {
        result.push(0);
    }
    result
}

fn wave(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"WAVE".to_vec();
    bytes.extend(parts.concat());
    chunk(b"RIFF", &bytes)
}

fn format(tag: u16, channels: u16, bits: u16) -> Vec<u8> {
    let mut bytes = tag.to_le_bytes().to_vec();
    let rate = 44_100u32;
    let align = channels * (bits / 8);
    bytes.extend(channels.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * u32::from(align)).to_le_bytes());
    bytes.extend(align.to_le_bytes());
    bytes.extend(bits.to_le_bytes());
    bytes
}

fn wav(fmt: &[u8], data: &[u8]) -> Vec<u8> {
    wave(&[chunk(b"fmt ", fmt), chunk(b"data", data)])
}

#[test]
fn all_sample_encodings_match_interleaved_pcm() {
    let mut reference = Analyzer::new(44_100, 2).unwrap();
    reference.process(&[-1.0, -0.5, 0.0, 0.25]).unwrap();
    let expected = reference.finish().unwrap();
    for (tag, bits, data) in [
        (1, 8, vec![0, 64, 128, 160]),
        (1, 16, vec![0, 128, 0, 192, 0, 0, 0, 32]),
        (1, 24, vec![0, 0, 128, 0, 0, 192, 0, 0, 0, 0, 0, 32]),
        (
            1,
            32,
            vec![0, 0, 0, 128, 0, 0, 0, 192, 0, 0, 0, 0, 0, 0, 0, 32],
        ),
        (
            3,
            32,
            [-1.0_f32, -0.5, 0.0, 0.25]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect(),
        ),
    ] {
        let bytes = wav(&format(tag, 2, bits), &data);
        assert_eq!(analyze_wav(&bytes[..]).unwrap(), expected);
    }
}

#[test]
fn skips_odd_metadata_and_handles_multiple_decoder_blocks() {
    let data = [0u8, 0, 128, 0, 0, 64].repeat(15_001);
    let bytes = wave(&[
        chunk(b"JUNK", b"odd"),
        chunk(b"fmt ", &format(1, 2, 24)),
        chunk(b"LIST", &[1; 70_001]),
        chunk(b"data", &data),
        chunk(b"LIST", b"after"),
    ]);
    let r = analyze_wav(BufReader::with_capacity(7, &bytes[..])).unwrap();
    assert_eq!(r.frames, 15_001);
    assert_eq!(r.peak, 1.0);
    assert_eq!(r.rms, 0.625_f64.sqrt());
}

#[test]
fn accepts_extensible_pcm_and_float_but_checks_the_full_guid() {
    for subtype in [1, 3] {
        let mut fmt = format(0xfffe, 1, 32);
        fmt.extend([22, 0, 32, 0, 4, 0, 0, 0]);
        fmt.extend([
            subtype, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71,
        ]);
        let sample = if subtype == 1 {
            0x4000_0000u32.to_le_bytes()
        } else {
            0.5f32.to_le_bytes()
        };
        assert_eq!(analyze_wav(&wav(&fmt, &sample)[..]).unwrap().peak, 0.5);
        fmt[39] ^= 1;
        assert!(analyze_wav(&wav(&fmt, &sample)[..]).is_err());
    }
}

#[test]
fn fails_cleanly_at_every_truncation_point() {
    let bytes = wave(&[
        chunk(b"JUNK", b"abc"),
        chunk(b"fmt ", &format(1, 1, 16)),
        chunk(b"data", &[1, 2, 3, 4]),
    ]);
    for size in 0..bytes.len() {
        assert!(analyze_wav(&bytes[..size]).is_err(), "length {size}");
    }
}

#[test]
fn rejects_bad_layouts_and_untrusted_sizes() {
    let fmt = format(1, 1, 16);
    let mut huge = wav(&fmt, &[0; 2]);
    huge[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut bad_align = fmt.clone();
    bad_align[12] = 1;
    for bytes in [
        huge,
        vec![0; 12],
        wave(&[chunk(b"data", &[1, 2])]),
        wave(&[chunk(b"fmt ", &fmt)]),
        wav(&fmt[..15], &[0; 2]),
        wav(&bad_align, &[0; 2]),
        wav(&format(0xfffe, 2, 16), &[0; 4]),
        wav(&format(7, 1, 8), &[0]),
        wav(&format(1, 0, 16), &[0; 2]),
        wav(&format(1, 33, 16), &[0; 66]),
    ] {
        assert!(analyze_wav(&bytes[..]).is_err());
    }
    assert!(matches!(
        analyze_wav(&wav(&fmt, &[])[..]),
        Err(Error::EmptyInput)
    ));
    assert!(matches!(
        analyze_wav(&wav(&fmt, &[0])[..]),
        Err(Error::PartialFrame)
    ));
    let nan = wav(&format(3, 1, 32), &f32::NAN.to_le_bytes());
    assert!(matches!(analyze_wav(&nan[..]), Err(Error::NonFiniteSample)));
}

fn pipe(bytes: &[u8]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sonorill"))
        .args(["--waveform", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn wav_and_cli_keep_the_original_beat_frame_numbers() {
    let mut audio = vec![128; 44_100 * 4];
    let expected = [0, 29_400, 58_800, 88_200, 117_600, 147_000];
    for &frame in &expected {
        audio[frame as usize] = 255;
    }
    let bytes = wav(&format(1, 1, 8), &audio);
    let r = analyze_wav(&bytes[..]).unwrap();
    assert_eq!(r.rhythm.bpm, Some(90.0));
    assert_eq!(r.rhythm.beat_frames, expected);
    let output = pipe(&bytes);
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains("\"bpm\": 90,"));
    assert!(json.contains("\"beat_frames\": [0, 29400, 58800, 88200, 117600, 147000]"));
}

#[test]
fn wav_and_cli_recognize_an_a_minor_triad() {
    let notes = [220.0, 261.6256, 329.6276];
    let data: Vec<u8> = (0..22_050)
        .flat_map(|i| {
            let phase = std::f64::consts::TAU * f64::from(i) / 44_100.0;
            let sum = notes.iter().map(|hz| (phase * hz).sin()).sum::<f64>();
            ((sum * 8_000.0) as i16).to_le_bytes()
        })
        .collect();
    let bytes = wav(&format(1, 1, 16), &data);
    let report = analyze_wav(&bytes[..]).unwrap();
    assert_eq!(report.tonality.key.unwrap().to_string(), "A minor");
    let output = pipe(&bytes);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("\"key\": \"A minor\"")
    );
}

#[test]
fn cli_reads_pipes_and_writes_finite_json_values() {
    let output = pipe(&wav(&format(1, 1, 8), &[128]));
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains("\"frames\": 1,"));
    assert!(json.contains("\"peak_dbfs\": null,"));
    assert!(json.contains("\"dominant_hz\": null,"));
    assert!(json.contains("\"key\": null,"));
    assert!(json.contains("\"key_confidence\": 0,"));
    assert!(json.contains("\"waveform\": [[0, 0]],"));
    let invalid = pipe(b"invalid wav");
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert!(!invalid.stderr.is_empty());
}

#[test]
fn cli_demo_reports_the_reference_tone() {
    let output = Command::new(env!("CARGO_BIN_EXE_sonorill"))
        .arg("--demo")
        .output()
        .unwrap();
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains("\"dominant_hz\": 750,"));
    assert!(json.contains("\"silence_frames\": [[0, 12000], [60000, 72000]],"));
    assert!(!json.contains("\"waveform\""));
}
