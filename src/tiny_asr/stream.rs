use std::error::Error;
use tinyasr::{Event, Options, Session};
use super::stt::{append_words, Stt};

/// Transcription of an audio received a chunk at a time.
pub struct SpeechStream<'m> {
    stt: &'m Stt,
    /// `None` if the language has to be detected: it takes the whole audio, so nothing is transcribed until the end.
    session: Option<Session<'m>>,
    /// Audio waiting for the detection of the language.
    samples: Vec<f32>,
    text: String,
}

impl<'m> SpeechStream<'m> {
    pub(super) const fn new(stt: &'m Stt, session: Option<Session<'m>>) -> Self {
        Self { stt, session, samples: Vec::new(), text: String::new() }
    }

    /// Adds a chunk of audio: 16 kHz, mono, 16 bit little endian PCM.
    /// Returns the text that became definitive, to be appended to the previous one; often empty.
    pub fn push(&mut self, pcm: &[u8]) -> Result<&str, Box<dyn Error>> {
        let samples = pcm_to_samples(pcm)?;
        let start = self.text.len();
        if let Some(session) = &mut self.session {
            append_events(&mut self.text, session.push(&samples));
        } else {
            self.samples.extend_from_slice(&samples);
        }
        Ok(self.text.get(start..).unwrap_or_default())
    }

    /// Ends the audio. Returns the text that was still missing.
    pub fn finish(&mut self) -> Result<&str, Box<dyn Error>> {
        let start = self.text.len();
        if let Some(session) = &mut self.session {
            append_events(&mut self.text, session.finish());
        } else {
            self.text = self.stt.transcribe(&self.samples)?;
        }
        Ok(self.text.get(start..).unwrap_or_default())
    }

    /// The whole text recognized so far.
    pub fn text(&self) -> &str {
        &self.text
    }
}

pub(super) fn new_session<'m>(models: &'m tinyasr::Models, language: &str) -> Result<Session<'m>, Box<dyn Error>> {
    Ok(Session::new(models, language, Options::default())?)
}

/// Appends the definitive words. `Event::Replace` never happens: it needs a paragraph model, which is not loaded.
fn append_events(text: &mut String, events: Vec<Event>) {
    for event in events {
        if let Event::Commit(words) = event {
            append_words(text, words);
        }
    }
}

fn pcm_to_samples(pcm: &[u8]) -> Result<Vec<f32>, Box<dyn Error>> {
    let (samples, rest) = pcm.as_chunks::<{ size_of::<i16>() }>();
    if !rest.is_empty() {
        return Err(format!("Invalid audio chunk of {} bytes: 16 bit samples expected", pcm.len()).into());
    }
    Ok(samples.iter()
        .map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32_768.0)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::pcm_to_samples;

    #[test]
    fn pcm_is_16_bit_little_endian() {
        let pcm: Vec<u8> = [0_i16, 0x4000, i16::MIN].iter().flat_map(|sample| sample.to_le_bytes()).collect();
        assert_eq!(pcm_to_samples(&pcm).expect("valid pcm"), [0.0, 0.5, -1.0]);
        assert_eq!(pcm_to_samples(&[]).expect("valid pcm"), [] as [f32; 0]);
        assert!(pcm_to_samples(&[1, 2, 3]).is_err());
    }
}
