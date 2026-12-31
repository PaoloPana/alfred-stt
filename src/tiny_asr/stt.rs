use std::error::Error;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use alfred_core::log;
use flate2::read::GzDecoder;
use super::stream::{new_session, SpeechStream};
use tinyasr::{lid, Files, Models, Transcription, Word, DEFAULT_BEAM, SAMPLE_RATE};

pub struct STT {
    models: Models,
    lid: Option<lid::Model>,
    language: Option<String>,
}

impl STT {
    /// Loads the models. `lid_model` is needed only to detect the language, if `language` is `None`.
    pub fn new(stt_model: &Path, vad_model: &Path, lid_model: Option<&Path>, language: Option<String>, threads: usize)
        -> Result<Self, Box<dyn Error>> {
        let asr = read_model(stt_model)?;
        let vad = read_model(vad_model)?;
        let mut models = Models::load(Files { asr: &asr, vad: &vad })
            .map_err(|err| format!("Unable to load {} and {}: {err}", stt_model.display(), vad_model.display()))?;
        models.set_threads(threads);
        if let Some(language) = &language {
            // fails now, and not at the first message, if the model does not have the language
            Transcription::new(&models, language, DEFAULT_BEAM)?;
        }
        let lid = lid_model.map(|path| load_lid(path, &vad, threads)).transpose()?;
        Ok(Self { models, lid, language })
    }

    fn get_language(&self, samples: &[f32]) -> Option<String> {
        self.language.clone().or_else(|| {
            let (language, probability) = self.lid.as_ref()?.detect(samples, &self.models.langs())?;
            log::debug!("Detected language: {language} ({probability})");
            Some(language)
        })
    }

    /// Returns the text spoken in the audio file, empty if there is no speech.
    pub fn convert(&self, filename: &str) -> Result<String, Box<dyn Error>> {
        self.transcribe(&read_audio(filename)?)
    }

    /// Starts the transcription of an audio received a chunk at a time.
    pub fn stream(&self) -> Result<SpeechStream<'_>, Box<dyn Error>> {
        let session = self.language.as_deref()
            .map(|language| new_session(&self.models, language))
            .transpose()?;
        Ok(SpeechStream::new(self, session))
    }

    pub(super) fn transcribe(&self, samples: &[f32]) -> Result<String, Box<dyn Error>> {
        let Some(language) = self.get_language(samples) else {
            log::debug!("No speech found");
            return Ok(String::new());
        };
        let mut transcription = Transcription::new(&self.models, &language, DEFAULT_BEAM)?;
        transcription.push(samples);
        transcription.finish();
        let mut text = String::new();
        append_words(&mut text, transcription.flatten());
        Ok(text)
    }
}

fn load_lid(path: &Path, vad: &[u8], threads: usize) -> Result<lid::Model, Box<dyn Error>> {
    let to_error = |err| format!("Unable to load {}: {err}", path.display());
    let mut lid = lid::Model::from_bytes(&read_model(path)?).map_err(to_error)?;
    lid.set_vad(vad).map_err(to_error)?;
    lid.set_threads(threads);
    Ok(lid)
}

/// Reads a model file, decompressing it if it is a `.gz`.
fn read_model(path: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    let to_error = |err| format!("Unable to read the model {}: {err} (see models/README.md)", path.display());
    let mut file = File::open(path).map_err(to_error)?;
    let mut bytes = Vec::new();
    if path.extension() == Some(OsStr::new("gz")) {
        GzDecoder::new(file).read_to_end(&mut bytes).map_err(to_error)?;
    } else {
        file.read_to_end(&mut bytes).map_err(to_error)?;
    }
    Ok(bytes)
}

/// Decodes any audio format supported by ffmpeg to the one of the models: mono, 16 kHz, f32.
fn read_audio(filename: &str) -> Result<Vec<f32>, Box<dyn Error>> {
    let output = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        // explicit protocol: a filename is never interpreted as an url
        .arg(format!("file:{filename}"))
        .args(["-vn", "-ac", "1", "-ar", &SAMPLE_RATE.to_string(), "-f", "f32le", "pipe:1"])
        .output()
        .map_err(|err| format!("Unable to run ffmpeg: {err}"))?;
    if !output.status.success() {
        return Err(format!("Unable to decode {filename}: {}", String::from_utf8_lossy(&output.stderr).trim()).into());
    }
    Ok(to_samples(&output.stdout))
}

fn to_samples(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(size_of::<f32>())
        .filter_map(|chunk| chunk.try_into().ok().map(f32::from_le_bytes))
        .collect()
}

pub(super) fn append_words(text: &mut String, words: impl IntoIterator<Item = Word>) {
    for word in words {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

#[cfg(test)]
mod tests {
    use super::{append_words, to_samples, Word};

    fn word(text: &str, join: bool) -> Word {
        Word { text: text.to_string(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn words_are_separated_by_spaces_unless_joined() {
        let mut text = String::new();
        append_words(&mut text, []);
        assert_eq!(text, "");
        append_words(&mut text, [word("Ciao", false), word("Alfred", false), word("!", true)]);
        assert_eq!(text, "Ciao Alfred!");
        append_words(&mut text, [word("Accendi", false)]);
        assert_eq!(text, "Ciao Alfred! Accendi");
    }

    #[test]
    fn samples_are_little_endian_f32() {
        let bytes: Vec<u8> = [0.5_f32, -1.0].iter().flat_map(|sample| sample.to_le_bytes()).collect();
        assert_eq!(to_samples(&bytes), [0.5, -1.0]);
    }
}
