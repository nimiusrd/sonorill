use sonorill::{Analyzer, Error, analyze_wav};
use std::fs;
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
    pipe_args(bytes, &["--waveform", "-"])
}

fn pipe_args(bytes: &[u8], args: &[&str]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sonorill"))
        .args(args)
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
    assert!(json.contains("\"metrics\": {"));
    assert!(json.contains("\"energy\": 0,"));
    assert!(json.contains("\"level_contour\": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]"));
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

#[test]
fn cli_search_recurses_deduplicates_and_skips_unusable_candidates() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("sonorill-{}-{nonce}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let album = root.join("album");
    fs::create_dir(&album).unwrap();
    let query = root.join("query.wav");
    let copy = album.join("同じ 音.WAV");
    let silent = root.join("silent.wav");
    let fmt = format(1, 1, 8);
    fs::write(&query, wav(&fmt, &[192; 4410])).unwrap();
    fs::copy(&query, &copy).unwrap();
    fs::write(&silent, wav(&fmt, &[128; 4410])).unwrap();
    fs::write(root.join("broken.wav"), b"broken").unwrap();
    fs::write(root.join("other.txt"), b"ignored").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&root, album.join("loop")).unwrap();

    let search = |options: &[&str], seed: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .arg("--similar")
            .args(options)
            .arg(seed)
            .arg(&root)
            .arg(&copy)
            .output()
            .unwrap()
    };
    let result = search(&[], &query);
    let diverse = search(&["--diverse"], &query);
    assert!(diverse.status.success());
    assert_eq!(diverse.stdout, result.stdout);
    let neighbors = search(&["--neighbors"], &query);
    assert!(neighbors.status.success());
    assert_eq!(neighbors.stdout, result.stdout);
    let profiles = [
        "balanced",
        "arrangement",
        "performance",
        "sound",
        "discovery",
        "style",
        "segment",
    ]
    .map(|name| search(&["--profile", name, "--limit", "1"], &query));
    let missing = search(&["--weights", "tempo=1"], &query);
    let quiet = search(&[], &silent);
    fs::remove_dir_all(&root).unwrap();
    assert!(result.status.success());
    for output in profiles {
        assert!(output.status.success());
        assert_eq!(output.stdout, result.stdout);
    }
    let json = String::from_utf8(result.stdout).unwrap();
    assert_eq!(json.matches("\"path\"").count(), 1);
    assert!(json.contains("同じ 音.WAV"));
    assert!(json.contains("\"score\": 1,"));
    assert!(json.contains("\"tempo\": null"));
    let warnings = String::from_utf8(result.stderr).unwrap();
    assert!(warnings.contains("broken.wav") && warnings.contains("silent.wav"));
    assert!(!warnings.contains("other.txt"));
    assert!(
        missing.status.success()
            && !String::from_utf8(missing.stdout)
                .unwrap()
                .contains("\"path\"")
    );
    assert!(!quiet.status.success() && quiet.stdout.is_empty());
}

#[test]
fn cli_arrangement_matches_explicit_weights_on_different_recordings() {
    let root = std::env::temp_dir().join(format!("sonorill-arrangement-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let query = root.join("query.wav");
    let other = root.join("other.wav");
    let fmt = format(1, 1, 8);
    fs::write(&query, wav(&fmt, &[192; 4410])).unwrap();
    fs::write(&other, wav(&fmt, &[96, 160, 112, 144].repeat(2205))).unwrap();
    let search = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .arg("--similar")
            .args(options)
            .arg(&query)
            .arg(&other)
            .output()
            .unwrap()
    };
    let preset = search(&["--profile", "arrangement"]);
    let explicit = search(&[
        "--weights",
        "timbre=5,harmony=40,tempo=5,rhythm=10,energy=5,structure=35",
    ]);
    let balanced = search(&[]);
    let discovery = search(&["--profile", "discovery"]);
    let acoustic = search(&["--weights", "timbre=60,tempo=5,rhythm=15,structure=20"]);
    fs::remove_dir_all(&root).unwrap();
    assert!(discovery.status.success() && acoustic.status.success());
    assert_eq!(discovery.stdout, acoustic.stdout);
    assert_ne!(discovery.stdout, balanced.stdout);
    assert!(preset.status.success() && explicit.status.success() && balanced.status.success());
    assert_eq!(preset.stdout, explicit.stdout);
    assert_ne!(preset.stdout, balanced.stdout);
}

#[test]
fn cli_work_map_excludes_the_query_work_and_keeps_one_hit_per_other_work() {
    let root = std::env::temp_dir().join(format!("sonorill-works-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let album = root.join("album");
    fs::create_dir(&album).unwrap();
    let manifest = root.join("works.tsv");
    let query = root.join("query.wav");
    let audio = wav(&format(1, 1, 8), &[192; 4410]);
    fs::write(&query, &audio).unwrap();
    fs::write(root.join("outside.wav"), &audio).unwrap();
    for name in ["a.wav", "b.wav", "c.wav", "別の曲.wav"] {
        fs::write(album.join(name), &audio).unwrap();
    }
    let search = |rows: &str, option: Option<&str>| {
        fs::write(&manifest, rows).unwrap();
        Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .arg("--similar")
            .args(option)
            .args(["--profile", "sound", "--limit", "2", "--work-map"])
            .arg(&manifest)
            .arg(&query)
            .arg(&album)
            .output()
            .unwrap()
    };
    let rows = concat!(
        "\u{feff}work\twav\r\nA\tquery.wav\r\nA\talbum/a.wav\r\n",
        "曲 B\talbum/c.wav\r\n曲 B\talbum/b.wav\r\nC\toutside.wav\r\n",
    );
    let result = search(rows, None);
    let diverse = search(rows, Some("--diverse"));
    assert!(diverse.status.success());
    assert_eq!(diverse.stdout, result.stdout);
    let neighbors = search(rows, Some("--neighbors"));
    assert!(neighbors.status.success());
    assert_eq!(neighbors.stdout, result.stdout);
    let invalid = [
        "id\twav\n",
        "work\twav\n\tquery.wav",
        "work\twav\nA\tquery.wav\tother",
        "work\twav\nA\tquery.wav\nB\t./query.wav",
        "work\twav\nA\tmissing.wav",
        "work\twav\nA\talbum",
    ]
    .map(|rows| search(rows, None));
    fs::remove_dir_all(&root).unwrap();

    assert!(result.status.success(), "{:?}", result.stderr);
    let json = String::from_utf8(result.stdout).unwrap();
    assert_eq!(json.matches("\"path\"").count(), 2);
    assert!(json.contains("b.wav") && json.contains("別の曲.wav"));
    assert!(
        invalid
            .iter()
            .all(|r| !r.status.success() && r.stdout.is_empty())
    );
}

#[test]
fn cli_rejects_invalid_search_options_before_reading_files() {
    for (option, value, reason) in [
        ("--limit", "0", "positive limit"),
        ("--profile", "other", "expected profile"),
        ("--weights", "bass=2", "unknown weight"),
        ("--weights", "tempo=0", "positive"),
        ("--weights", "tempo=2,tempo=1", "duplicate"),
        ("--weights", "energy=-1", "0 to 65535"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .args(["--similar", option, value, "query.wav", "album"])
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains(reason));
    }
}

#[test]
fn cli_rejects_conflicting_or_repeated_search_options() {
    for flags in [
        ["--profile", "style", "--weights", "timbre=1"],
        ["--weights", "timbre=1", "--profile", "segment"],
        ["--profile", "balanced", "--profile", "performance"],
        ["--work-map", "a.tsv", "--work-map", "b.tsv"],
        ["--diverse", "--limit", "2", "--diverse"],
        ["--neighbors", "--limit", "2", "--neighbors"],
        ["--neighbors", "--limit", "2", "--diverse"],
        ["--diverse", "--limit", "2", "--neighbors"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .arg("--similar")
            .args(flags)
            .args(["query.wav", "album"])
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains("only once"));
    }
}

#[test]
fn sampled_key_seeks_past_metadata_and_checks_both_modes() {
    use sonorill::{KeyCheck, check_wav_key};
    use std::io::Cursor;

    let frames = 132_413;
    let mut samples = vec![0_u8; frames * 4];
    let mut expected = Vec::new();
    for (regions, third) in KeyCheck::ranges(frames as u64, 44_100)
        .unwrap()
        .into_iter()
        .zip([261.6256, 277.1826])
    {
        let mut joined = Vec::new();
        for region in regions {
            for i in region {
                let phase = std::f64::consts::TAU * joined.len() as f64 / (4.0 * 44_100.0);
                let sum = [220.0, third, 329.6276]
                    .iter()
                    .map(|hz| (phase * hz).sin())
                    .sum::<f64>();
                let sample = (sum * 8000.0) as i16;
                let frame = [sample.to_le_bytes(), (-sample).to_le_bytes()].concat();
                samples[i as usize * 4..i as usize * 4 + 4].copy_from_slice(&frame);
                joined.extend(frame);
            }
        }
        expected.push(
            analyze_wav(&wav(&format(1, 2, 16), &joined)[..])
                .unwrap()
                .tonality,
        );
    }
    let bytes = wave(&[
        chunk(b"JUNK", b"odd"),
        chunk(b"fmt ", &format(1, 2, 16)),
        chunk(b"data", &samples),
    ]);
    let mut cursor = Cursor::new([b"prefix".as_slice(), &bytes].concat());
    cursor.set_position(6);
    let check = check_wav_key(BufReader::with_capacity(16384, cursor), 1).unwrap();
    assert_eq!(check.estimates.as_slice(), expected);
    assert_eq!(check.estimates[0].key.unwrap().to_string(), "A minor");
    assert_eq!(check.estimates[1].key.unwrap().to_string(), "A major");
    assert_eq!(check.key(), None);
}

#[test]
fn sampled_key_requires_nonempty_disjoint_excerpts_and_complete_data() {
    use sonorill::check_wav_key;
    use std::io::Cursor;
    let samples = vec![128; 44_100 * 3];
    let bytes = wav(&format(1, 1, 8), &samples);
    let silent = check_wav_key(Cursor::new(&bytes), 1).unwrap();
    assert!(silent.estimates.iter().all(|t| t.key.is_none()));
    assert_eq!(silent.key(), None);
    for seconds in [0, 2, u32::MAX] {
        assert!(matches!(
            check_wav_key(Cursor::new(&bytes), seconds),
            Err(Error::InvalidKeyBudget)
        ));
    }
    assert!(
        matches!(check_wav_key(Cursor::new(&bytes[..bytes.len()-1]), 1),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof)
    );
    let partial = wav(&format(1, 2, 16), &[0; 5]);
    assert!(matches!(
        check_wav_key(Cursor::new(partial), 1),
        Err(Error::PartialFrame)
    ));
    let bad = wav(&format(1, 0, 16), &[]);
    assert!(matches!(
        check_wav_key(Cursor::new(bad), 1),
        Err(Error::InvalidFormat)
    ));
}

#[test]
fn cli_key_check_reports_only_the_shared_key_and_the_two_estimates() {
    let data: Vec<u8> = (0..88_200)
        .flat_map(|i| {
            let phase = std::f64::consts::TAU * f64::from(i) / 44_100.0;
            let sum = [220.0, 261.6256, 329.6276]
                .iter()
                .map(|hz| (phase * hz).sin())
                .sum::<f64>();
            ((sum * 8000.0) as i16).to_le_bytes()
        })
        .collect();
    let file = std::env::temp_dir().join(format!("sonorill-key-test-{}.wav", std::process::id()));
    let mut writer = fs::File::create_new(&file).unwrap();
    writer.write_all(&wav(&format(1, 1, 16), &data)).unwrap();
    drop(writer);
    let result = Command::new(env!("CARGO_BIN_EXE_sonorill"))
        .args(["--check-key", "1"])
        .arg(&file)
        .output();
    fs::remove_file(file).unwrap();
    let output = result.unwrap();
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).unwrap();
    assert_eq!(json.matches(r#""key": "A minor""#).count(), 3);
    assert_eq!(json.matches(r#""key_confidence":"#).count(), 2);
    assert!(json.contains(r#""seconds_per_estimate": 1"#));
    assert!(!json.contains("bpm"));
    for args in ["", "1", "0 file", "1.5 file", "1 -", "2 a b"] {
        let output = Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .arg("--check-key")
            .args(args.split_whitespace())
            .output()
            .unwrap();
        assert!(!output.status.success() && output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("expected --check-key")
        );
    }
}

#[test]
fn loop_key_matches_pcm_through_the_cli_and_through_decoder_blocks() {
    let mut pcm: Vec<f32> = (0..22_057)
        .flat_map(|i| {
            let phase = std::f64::consts::TAU * f64::from(i) / 44_100.0;
            let x = [220.0, 261.6256, 329.6276]
                .map(|hz| (phase * hz).sin())
                .iter()
                .sum::<f64>() as f32;
            [x / 4.0, -x / 4.0]
        })
        .collect();
    let expected = sonorill::Tonality::from_loop(44_100, 2, &pcm).unwrap();
    let mut previous = None;
    for shift in [0, 313, 11_027] {
        pcm.rotate_left(shift * 2);
        let data: Vec<_> = pcm.iter().copied().flat_map(f32::to_le_bytes).collect();
        let bytes = wav(&format(3, 2, 32), &data);
        assert_eq!(sonorill::loop_wav_key(&bytes[..]).unwrap(), expected);
        let output = pipe_args(&bytes, &["--loop-key", "-"]);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("\"key\": \"A minor\""));
        assert!(text.contains("\"chroma\": ["));
        assert!(text.contains("\"key_confidence\": "));
        if let Some(first) = previous.replace(text.clone()) {
            assert_eq!(first, text);
        }
    }
}

#[test]
fn loop_reader_validates_format_and_caps_untrusted_sample_counts_before_reading() {
    use sonorill::loop_wav_key;
    let mut bytes = wav(&format(1, 1, 8), &[]);
    let samples = 8_388_609u32;
    bytes[4..8].copy_from_slice(&(36 + samples).to_le_bytes());
    bytes[40..44].copy_from_slice(&samples.to_le_bytes());
    assert!(matches!(loop_wav_key(&bytes[..]), Err(Error::Wav(reason)) if reason.contains("loop")));
    for input in [
        wav(&format(1, 0, 16), &[0; 4]),
        wav(&format(1, 33, 16), &[0; 66]),
        wav(&format(1, 2, 16), &[0; 3]),
        wav(&format(3, 1, 32), &f32::INFINITY.to_le_bytes()),
    ] {
        assert!(loop_wav_key(&input[..]).is_err());
    }
    for args in [vec!["--loop-key"], vec!["--loop-key", "-", "-"]] {
        assert!(!pipe_args(&[], &args).status.success());
    }
}
