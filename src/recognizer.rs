//! Which language is spoken, and what is said.

use std::fs;
use std::path::Path;

use tinyasr::{DEFAULT_BEAM, DEFAULT_CONTEXT_SCORE, Models, Transcription, Word, lid};

use crate::Failure;

/// The Persian model also writes the English words inside Persian speech, so only speech that is mostly English goes to
/// the English one. Measured: clear English 0.75, Persian at most 0.03.
const MOSTLY_ENGLISH: f32 = 0.5;

pub struct Recognizer {
    persian: Models,
    english: Models,
    languages: lid::Model,
}

pub struct Transcript {
    /// Empty when nobody spoke.
    pub text: String,
    pub language: &'static str,
}

impl Recognizer {
    pub fn load(folder: &str, threads: usize) -> Result<Recognizer, &'static str> {
        let folder = Path::new(folder);
        let vad = folder.join("silero_vad.onnx");
        let models = |name: &str| {
            let mut models = Models::load_file(folder.join(name), &vad)?;
            models.set_threads(threads);
            Ok::<_, &'static str>(models)
        };
        let mut languages = lid::Model::from_file(folder.join("tinylid.bin"))?;
        languages.set_vad(&fs::read(&vad).map_err(|_| "vad file: cannot read")?)?;
        languages.set_threads(threads);
        Ok(Recognizer { persian: models("fa.tzf")?, english: models("en-ru-uk.tzf")?, languages })
    }

    pub fn transcribe(&self, samples: &[f32], phrases: &[String]) -> Result<Transcript, Failure> {
        let english = self.languages.detect(samples, &["fa", "en"]).is_some_and(|(language, sure)| language == "en" && sure >= MOSTLY_ENGLISH);
        let (models, language) = if english { (&self.english, "en") } else { (&self.persian, "fa") };
        let mut transcription = Transcription::new(models, language, DEFAULT_BEAM).map_err(|_| (500, "failed"))?;
        let phrases: Vec<&str> = phrases.iter().map(String::as_str).collect();
        transcription.set_context_phrases(&phrases, DEFAULT_CONTEXT_SCORE);
        transcription.push(samples);
        transcription.finish();
        Ok(Transcript { text: joined(transcription.flatten()), language })
    }
}

fn joined(words: impl Iterator<Item = Word>) -> String {
    words.fold(String::new(), |mut text, word| {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text + word.text.trim()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_words_together() {
        let word = |text: &str, join| Word { text: text.into(), start: 0.0, end: 0.0, join };
        assert_eq!(joined([word("سلام،", false), word("لاگ", false), word("‌ها", true)].into_iter()), "سلام، لاگ‌ها");
        assert_eq!(joined([].into_iter()), "");
    }
}
