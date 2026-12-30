//! Use the same length-prefixed frames and modem defaults as Sonar's CLI.
use sonar::{
    dtp::{
        PhysicalLayer,
        datalink::{FrameKind, Framer},
    },
    phy::{LEADER_CHARS, SonarPhy},
    prelude::*,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modulation {
    #[default]
    Fsk,
    Dbpsk,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Checksum {
    Eight,
    #[default]
    Sixteen,
    ThirtyTwo,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Correction {
    #[default]
    Off,
    Hamming,
    Repeat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub modulation: Modulation,
    pub checksum: Checksum,
    pub correction: Correction,
}

pub type Frames = Framer<Box<dyn Check>, Box<dyn Fec>>;

impl Settings {
    fn modem(self) -> Box<dyn Modem> {
        match self.modulation {
            Modulation::Fsk => Box::new(Fsk::default()),
            Modulation::Dbpsk => Box::new(Dbpsk::default()),
        }
    }
    pub fn phy(self, rate: u32) -> SonarPhy<Box<dyn Modem>> {
        SonarPhy::new(
            self.modem(),
            Signal {
                sample_rate: rate,
                ..Default::default()
            },
            Default::default(),
        )
    }
    pub fn framer(self) -> Frames {
        let check: Box<dyn Check> = match self.checksum {
            Checksum::Eight => Box::new(Crc8),
            Checksum::Sixteen => Box::new(Crc16),
            Checksum::ThirtyTwo => Box::new(Crc32),
        };
        let fec: Box<dyn Fec> = match self.correction {
            Correction::Off => Box::new(NoFec),
            Correction::Hamming => Box::new(Hamming74),
            Correction::Repeat => Box::new(Repetition::default()),
        };
        Framer::new(FrameKind::LengthPrefixed).check(check).fec(fec)
    }
    pub fn name(self) -> &'static str {
        match self.modulation {
            Modulation::Fsk => "FSK",
            Modulation::Dbpsk => "DBPSK",
        }
    }
    pub fn summary(self) -> String {
        let check = match self.checksum {
            Checksum::Eight => 8,
            Checksum::Sixteen => 16,
            Checksum::ThirtyTwo => 32,
        };
        let correction = match self.correction {
            Correction::Off => "No FEC",
            Correction::Hamming => "Hamming (7,4)",
            Correction::Repeat => "Repeat ×3",
        };
        format!("{}  ·  CRC-{check}  ·  {correction}", self.name())
    }
    pub fn packet(self, text: &str) -> Result<Packet> {
        if text.is_empty() {
            return Err("Enter a message first.".into());
        }
        let frame = self.framer().encode_frame(text.as_bytes())?;
        let seconds = self
            .phy(Signal::default().sample_rate)
            .transmission_secs(frame.len());
        Ok(Packet { frame, seconds })
    }
    /// Render a complete serial character with Sonar's actual leader and symbol timing.
    pub fn trace(self, byte: u8) -> Vec<f32> {
        let timing = Signal::default();
        let n = (timing.sample_rate * 10 / timing.baud) as usize;
        let samples = self.phy(timing.sample_rate).transmit(&[byte]);
        samples[n * LEADER_CHARS..n * (LEADER_CHARS + 1)].to_vec()
    }
    pub fn simulate(self, text: &str, noise: f32) -> Result<bool> {
        let packet = self.packet(text)?;
        let mut room = Simulated::new(self.modem()).noise(noise);
        room.transmit(&packet.frame)?;
        let messages = self.framer().extend(&room.receive()?);
        Ok(messages.len() == 1 && messages[0].as_ref() == text.as_bytes())
    }
}

pub struct Packet {
    pub frame: Vec<u8>,
    pub seconds: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_compatible_and_utf8_limited() {
        let link = Link::new(Simulated::new(Fsk::default()));
        let s = Settings::default();
        let text = "Hello, océano!";
        let packet = s.packet(text).unwrap();
        assert_eq!(
            packet.frame,
            link.framer().encode_frame(text.as_bytes()).unwrap()
        );
        assert!(s.packet("").is_err());
        assert!(s.packet(&"a".repeat(255)).is_ok());
        assert!(s.packet(&"é".repeat(128)).is_err());
        assert_eq!(s.trace(packet.frame[0]).len(), 1600);
    }
    #[test]
    fn simulation_decodes_both_modems() {
        for modulation in [Modulation::Fsk, Modulation::Dbpsk] {
            let s = Settings {
                modulation,
                ..Default::default()
            };
            assert!(s.simulate("Sonar 🌊", 0.15).unwrap());
        }
    }
    #[test]
    fn split_frames_round_trip() {
        for checksum in [Checksum::Eight, Checksum::Sixteen, Checksum::ThirtyTwo] {
            for correction in [Correction::Off, Correction::Hamming, Correction::Repeat] {
                let s = Settings {
                    checksum,
                    correction,
                    ..Default::default()
                };
                let mut rx = s.framer();
                let pkt = s.packet("test").unwrap();
                let decoded: Vec<_> = pkt.frame.chunks(3).flat_map(|c| rx.extend(c)).collect();
                assert_eq!(decoded.len(), 1);
                assert_eq!(decoded[0].as_ref(), b"test");
            }
        }
    }
}
