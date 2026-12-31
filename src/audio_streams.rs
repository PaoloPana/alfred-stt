use std::collections::HashMap;
use std::error::Error;
use std::time::{Duration, Instant};
use alfred_core::{log, tokio, AlfredModule};
use alfred_core::message::{Message, MessageType};
use crate::tiny_asr::stream::SpeechStream;
use crate::tiny_asr::stt::Stt;
use crate::{MODULE_NAME, STT_ENDED_EVENT, STT_STARTED_EVENT};

/// The text as it is recognized: `StreamText` chunks to be concatenated, with the stream id of the audio.
const TRANSCRIPT_EVENT: &str = "transcript";
/// The whole text, at the end of the audio.
const TRANSCRIBED_EVENT: &str = "transcribed";
/// A stream without chunks for this long is lost: its sender stopped before the final one.
const STREAM_TIMEOUT: Duration = Duration::from_secs(30);

struct AudioStream<'m> {
    speech: SpeechStream<'m>,
    next_audio_sequence: u32,
    next_text_sequence: u32,
    last_chunk: Instant,
}

/// The audio streams being received, by stream id.
pub struct AudioStreams<'m> {
    stt: &'m Stt,
    streams: HashMap<String, AudioStream<'m>>,
}

impl<'m> AudioStreams<'m> {
    pub fn new(stt: &'m Stt) -> Self {
        Self { stt, streams: HashMap::new() }
    }

    /// Transcribes a chunk of audio, publishing the recognized text. After an error the stream is dropped.
    // the state of a transcription is not `Send`: the module has only the main task, which never changes thread
    #[allow(clippy::future_not_send)]
    pub async fn manage_chunk(&mut self, module: &mut AlfredModule, message: &Message) -> Result<(), Box<dyn Error>> {
        let id = &message.stream_id;
        let mut stream = if let Some(stream) = self.streams.remove(id) {
            stream
        } else {
            self.drop_lost_streams();
            if message.payload.is_empty() {
                log::debug!("Ignoring empty chunk of the unknown stream {id}");
                return Ok(());
            }
            let speech = self.stt.stream()?;
            module.send_event(MODULE_NAME, STT_STARTED_EVENT, &Message::default()).await?;
            AudioStream { speech, next_audio_sequence: 0, next_text_sequence: 0, last_chunk: Instant::now() }
        };
        let result = stream.manage_chunk(module, message).await;
        if result.is_err() || message.is_final {
            module.send_event(MODULE_NAME, STT_ENDED_EVENT, &Message::default()).await?;
        } else {
            self.streams.insert(id.clone(), stream);
        }
        result
    }

    fn drop_lost_streams(&mut self) {
        self.streams.retain(|id, stream| {
            let is_alive = stream.last_chunk.elapsed() < STREAM_TIMEOUT;
            if !is_alive {
                log::warn!("Dropping the audio stream {id}: it never ended");
            }
            is_alive
        });
    }
}

impl AudioStream<'_> {
    #[allow(clippy::future_not_send)]
    async fn manage_chunk(&mut self, module: &mut AlfredModule, message: &Message) -> Result<(), Box<dyn Error>> {
        let id = &message.stream_id;
        if message.sequence != self.next_audio_sequence {
            log::warn!("Audio stream {id}: received chunk {} instead of {}", message.sequence, self.next_audio_sequence);
        }
        self.next_audio_sequence = message.sequence.wrapping_add(1);

        // CPU bound: block_in_place keeps the connection to the broker alive meanwhile
        let text = tokio::task::block_in_place(|| -> Result<String, Box<dyn Error>> {
            let mut text = self.speech.push(&message.payload)?.to_string();
            if message.is_final {
                text.push_str(self.speech.finish()?);
            }
            Ok(text)
        })?;
        self.last_chunk = Instant::now();

        if !text.is_empty() || message.is_final {
            // the reply is optional: the text is also available through the events
            if !message.response_topics.is_empty() {
                let (response_topic, reply) = message.reply_chunk(
                    text.clone(), MessageType::StreamText, message.is_final, id.clone(), self.next_text_sequence
                )?;
                module.send(&response_topic, &reply).await?;
            }
            let chunk = Message {
                payload: text.into(),
                message_type: MessageType::StreamText,
                stream_id: id.clone(),
                sequence: self.next_text_sequence,
                is_final: message.is_final,
                ..Message::default()
            };
            module.send_event_stream(MODULE_NAME, TRANSCRIPT_EVENT, chunk).await?;
            self.next_text_sequence += 1;
        }
        if message.is_final {
            let transcribed = Message {
                payload: self.speech.text().to_string().into(),
                message_type: MessageType::Text,
                ..Message::default()
            };
            module.send_event(MODULE_NAME, TRANSCRIBED_EVENT, &transcribed).await?;
        }
        Ok(())
    }
}
