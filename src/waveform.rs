const MAX_BINS: usize = 512;

/// Sample bounds over one or more consecutive frames, including all channels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Envelope {
    /// Least sample in the bin.
    pub min: f32,
    /// Greatest sample in the bin.
    pub max: f32,
}

impl Envelope {
    fn merge(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
}

/// A bounded waveform preview. Adjacent bins merge as the stream grows.
#[derive(Debug, PartialEq)]
pub struct Waveform {
    /// Bin width in frames. The final bin may be shorter.
    pub frames_per_bin: u64,
    /// Up to 512 envelopes in playback order.
    pub bins: Vec<Envelope>,
}

impl Waveform {
    pub(crate) fn new() -> Self {
        Self {
            frames_per_bin: 1,
            bins: Vec::with_capacity(MAX_BINS),
        }
    }

    pub(crate) fn push(&mut self, frame: u64, bounds: Envelope) {
        if !frame.is_multiple_of(self.frames_per_bin) {
            let last = self
                .bins
                .last_mut()
                .expect("a bin started on the preceding boundary");
            *last = last.merge(bounds);
            return;
        }

        // Only combine full bins, and reuse the existing allocation.
        if self.bins.len() == MAX_BINS {
            for i in 0..MAX_BINS / 2 {
                self.bins[i] = self.bins[2 * i].merge(self.bins[2 * i + 1]);
            }
            self.bins.truncate(MAX_BINS / 2);
            self.frames_per_bin *= 2;
        }
        self.bins.push(bounds);
    }
}
