#[derive(Debug, Clone, PartialEq)]
pub struct Transport {
    pub index: usize,
    pub pos: f32,
    pub playing: bool,
    pub repeat: bool,
}

pub const DURATIONS: [f32; 3] = [204.0, 189.0, 220.0];

impl Transport {
    pub fn seek(&mut self, seconds: f32) {
        if !seconds.is_finite() {
            return;
        }
        self.pos = seconds.clamp(0.0, self.duration());
    }

    pub fn step(&mut self, delta: i32) {
        let len = DURATIONS.len() as i64;
        self.index = ((self.index as i64 + delta as i64).rem_euclid(len)) as usize;
        self.pos = 0.0;
    }

    pub fn tick(&mut self, dt: f32) {
        if !self.playing || !dt.is_finite() || dt < 0.0 {
            return;
        }

        let duration = self.duration();
        let next = self.pos + dt;

        if next < duration {
            self.pos = next;
        } else if self.repeat {
            self.pos = next.rem_euclid(duration);
        } else {
            self.index = (self.index + 1) % DURATIONS.len();
            self.pos = 0.0;
        }
    }

    pub fn duration(&self) -> f32 {
        DURATIONS[self.index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_clock_stays_on_selected_line_until_resume() {
        let mut t = Transport {
            index: 0,
            pos: 0.,
            playing: false,
            repeat: false,
        };
        t.seek(17.5);
        t.tick(6.);
        t.seek(f32::NAN);
        assert_eq!(t.pos, 17.5);
        t.playing = true;
        t.tick(0.5);
        assert_eq!(t.pos, 18.);
    }

    #[test]
    fn seek_clamps_to_track_bounds() {
        let mut transport = Transport {
            index: 1,
            pos: 0.0,
            playing: false,
            repeat: false,
        };

        transport.seek(-10.0);
        assert_eq!(transport.pos, 0.0);

        transport.seek(999.0);
        assert_eq!(transport.pos, transport.duration());
    }

    #[test]
    fn step_wraps_index_and_resets_position() {
        let mut transport = Transport {
            index: 0,
            pos: 42.0,
            playing: true,
            repeat: false,
        };

        transport.step(-1);
        assert_eq!(transport.index, 2);
        assert_eq!(transport.pos, 0.0);

        transport.step(4);
        assert_eq!(transport.index, 0);
        assert_eq!(transport.pos, 0.0);
    }

    #[test]
    fn tick_handles_playback_end_and_repeat() {
        let mut transport = Transport {
            index: 0,
            pos: 203.0,
            playing: true,
            repeat: false,
        };

        transport.tick(2.0);
        assert_eq!(transport.index, 1);
        assert_eq!(transport.pos, 0.0);

        transport.pos = 188.0;
        transport.repeat = true;
        transport.tick(2.0);
        assert_eq!(transport.index, 1);
        assert_eq!(transport.pos, 1.0);

        transport.tick(-1.0);
        transport.tick(f32::NAN);
        assert_eq!(transport.pos, 1.0);
    }
}
