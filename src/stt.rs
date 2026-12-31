mod audio_streams;
mod tiny_asr;

use std::error::Error;
use std::path::Path;
use std::str::FromStr;
use std::thread;
use alfred_core::{log, tokio, AlfredModule};
use alfred_core::config::Config;
use alfred_core::message::{Message, MessageType};
use audio_streams::AudioStreams;
use tiny_asr::stt::Stt;

const MODULE_NAME: &str = "stt";
const STT_TOPIC: &str = "stt";
const DEFAULT_STT_MODEL: &str = "models/en-es-it-pt.tzf.gz";
const DEFAULT_VAD_MODEL: &str = "models/silero_vad.onnx.gz";
const DEFAULT_LID_MODEL: &str = "models/tinylid.bin.gz";
const MAX_DEFAULT_THREADS: usize = 4;
const STT_STARTED_EVENT: &str = "stt_started";
const STT_ENDED_EVENT: &str = "stt_ended";

/// Value of `key` in the module section, `None` if it is missing or empty.
fn get_value(config: &Config, key: &str) -> Option<String> {
    config.get_module_value(key).filter(|value| !value.trim().is_empty())
}

fn get_threads(config: &Config) -> Result<usize, Box<dyn Error>> {
    get_value(config, "threads").map_or_else(
        || Ok(thread::available_parallelism().map_or(1, |n| n.get().min(MAX_DEFAULT_THREADS))),
        |value| usize::from_str(&value).map_err(|_| format!("Invalid value for threads: \"{value}\"").into())
    )
}

fn get_stt(config: &Config) -> Result<Stt, Box<dyn Error>> {
    let stt_model = get_value(config, "stt_model").unwrap_or_else(|| DEFAULT_STT_MODEL.to_string());
    let vad_model = get_value(config, "vad_model").unwrap_or_else(|| DEFAULT_VAD_MODEL.to_string());
    let threads = get_threads(config)?;
    let language = get_value(config, "stt_language");
    // the language is detected only if it is not configured
    let lid_model = language.is_none()
        .then(|| get_value(config, "lid_model").unwrap_or_else(|| DEFAULT_LID_MODEL.to_string()));
    Stt::new(Path::new(&stt_model), Path::new(&vad_model), lid_model.as_deref().map(Path::new), language, threads)
}

/// Transcribes the audio file of the message, notifying the start and the end of the operation.
async fn transcribe(module: &mut AlfredModule, stt: &Stt, message: &Message) -> Result<String, Box<dyn Error>> {
    let filename = message.text()?;
    module.send_event(MODULE_NAME, STT_STARTED_EVENT, &Message::default()).await?;
    // CPU bound: block_in_place keeps the connection to the broker alive meanwhile
    let result = tokio::task::block_in_place(|| stt.convert(filename)).map_err(|err| err.to_string());
    module.send_event(MODULE_NAME, STT_ENDED_EVENT, &Message::default()).await?;
    result.map_err(Into::into)
}

async fn manage_message(module: &mut AlfredModule, stt: &Stt, message: &Message) -> Result<(), Box<dyn Error>> {
    let (response_topic, response) = if message.message_type == MessageType::Audio {
        let response_text = transcribe(module, stt, message).await?;
        message.reply(response_text, MessageType::Text)?
    } else {
        message.reply(message.payload.clone(), message.message_type.clone())?
    };
    module.send(&response_topic, &response).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();
    let mut module = AlfredModule::new(MODULE_NAME, env!("CARGO_PKG_VERSION")).await?;
    log::debug!("Loading STT...");
    let stt = get_stt(&module.config)?;
    let mut audio_streams = AudioStreams::new(&stt);
    module.listen(STT_TOPIC).await?;
    log::info!("STT ready");

    loop {
        let received = if let Some(timeout) = audio_streams.next_timeout() {
            // a message already received wins over an expired timeout
            tokio::time::timeout_at(timeout.into(), module.receive()).await.ok()
        } else {
            Some(module.receive().await)
        };
        let Some(received) = received else {
            if let Err(err) = audio_streams.drop_lost_streams(&mut module).await {
                log::error!("Unable to notify the end of the lost audio streams: {err}");
            }
            continue;
        };
        let (topic, message) = received?;
        if topic == STT_TOPIC {
            let result = if message.message_type == MessageType::StreamAudio {
                audio_streams.manage_chunk(&mut module, &message).await
            } else {
                log::debug!("{topic}: {message:?}");
                manage_message(&mut module, &stt, &message).await
            };
            // a wrong message (e.g. an unreadable audio file) must not stop the module
            if let Err(err) = result {
                log::error!("Unable to manage the message {}: {err}", message.id);
            }
        }
    }
}
