# Sonorill

[日本語](README.ja.md)

Sonorill measures levels, finds quiet passages, builds a waveform preview and
summarizes the frequency content of an audio stream. The Rust library and CLI
use only the standard library. The build and tests have no third-party dependencies.

## Try it

With a Rust toolchain installed, run the built-in example from this checkout.

```sh
cargo run --frozen --quiet --release -- --demo
```

The demo analyzes one second of a 750 Hz tone at half amplitude, with 250 ms
of silence on each side. Look for `dominant_hz` of 750, `peak_dbfs` near −6.02
and `silence_frames` of `[[0, 12000], [60000, 72000]]`. No audio device is used.

Run the same executable on a WAV file or a pipe. The CLI writes one JSON object
to stdout and reports errors on stderr with a nonzero exit code.

```sh
target/release/sonorill track.wav
target/release/sonorill --waveform track.wav > report.json
target/release/sonorill - < track.wav
```

## Use the library

For a local checkout next to your application, add this to the application's Cargo manifest.

```toml
[dependencies]
sonorill = { path = "../sonorill" }
```

Pass decoded, interleaved `f32` samples to one analyzer per track. Full scale
is 1.0. Values outside ±1.0 are retained. Chunks can end between channels.

```rust
use sonorill::Analyzer;

fn main() -> Result<(), sonorill::Error> {
    let mut analyzer = Analyzer::new(48_000, 2)?;
    analyzer.process(&[0.25, -0.25, 0.5])?;
    analyzer.process(&[-0.5])?;
    let report = analyzer.finish()?;
    assert_eq!(report.frames, 2);
    assert_eq!(report.peak, 0.5);
    Ok(())
}
```

For WAV, call `sonorill::analyze_wav(reader)` with any `std::io::Read`, such as
a buffered file. Both entry points return the same [Report](src/lib.rs).
The reader consumes the first `data` chunk following `fmt ` in a little-endian
RIFF/WAVE file. It accepts unsigned 8-bit PCM, signed 16/24/32-bit PCM and
32-bit IEEE float, including their extensible formats. Compressed audio and
RF64 require a separate decoder that supplies PCM.

## Read the report

A frame contains one sample from each channel at the same instant. Sonorill
accepts 1–32 channels and a positive sample rate. It rejects empty streams,
incomplete final frames and non-finite samples.

| JSON fields | Interpretation |
| --- | --- |
| `frames`, `sample_rate`, `channels`, `duration_seconds` | Duration equals frame count divided by sample rate. |
| `peak`, `rms` | Maximum absolute sample and root mean square over all samples. |
| `peak_dbfs`, `rms_dbfs` | 20 × log₁₀ of the matching linear amplitude. Zero maps to `null`. These are sample-level measurements. |
| `silence_frames` | Half-open ranges `[start, end)` lasting at least 100 ms where every channel stays at or below −60 dBFS. Divide indices by the sample rate for seconds. |
| `waveform`, `frames_per_bin` | With `--waveform`, up to 512 ordered `[min, max]` pairs across channels. The last bin may be shorter. Always available in the library. |
| `dominant_hz`, `centroid_hz` | Strongest bin center (including DC) and power-weighted mean frequency. Both are `null` for zero power. |
| `band_edges_hz`, `band_power` | Lower inclusive edges of seven bands and their fractions of total power. The last band includes Nyquist. Empty bands have zero power. |

The [FFT](src/spectrum.rs) uses 4,096 frames with a sine window and 50% overlap.
Zero padding covers both ends. Power is summed across channels so opposite
polarities cannot cancel. Bin spacing is `sample_rate / 4096` Hz. A 440 Hz tone
at 44.1 kHz can peak at 441.43 Hz. The strongest bin identifies a spectral peak,
which may be a harmonic of the perceived pitch.

The PCM buffer scales with channel count. The waveform merges neighboring
bins as needed. Only the list of silence ranges grows with the number of
detected intervals. Run analysis on a worker if playback has a real-time deadline.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen
cargo tree --frozen -e all
```

The dependency tree should contain only Sonorill. The test suite generates its
own signals and WAV fixtures. Cargo forbids unsafe code in all targets.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
