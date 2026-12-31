# alfred-stt

Alfred module that transcribes audio locally, using [TinyASR](https://github.com/dkaraush/tinyasr).
It is the offline alternative to `alfred-openai-stt`: run only one of the two, they listen to the same topic.

- Listens to `stt`: an `Audio` message (payload: path of the audio file) is answered with a `Text` message;
  any other message is forwarded unchanged to its response topic
- Sends the events `event.stt.stt_started` and `event.stt.stt_ended`

### Audio streams
If `stream_topic` is set, it also transcribes the audio streamed by `alfred-mic` while the user is still speaking.
It expects `StreamAudio` chunks with a binary payload: 16 kHz, mono, 16 bit little endian PCM; the last chunk has
`is_final` set. No reply is sent, the text is published with these events, between `stt_started` and `stt_ended`:

- `event.stt.transcript`: `StreamText` chunks with the same `stream_id` of the audio, sent as soon as some words are
  definitive (usually at a pause) and to be concatenated as they are; the last one has `is_final` set
- `event.stt.transcribed`: a `Text` with the whole text, at the end of the audio

Without `stt_language` the language is detected on the whole audio, so all the text arrives at the end.

If the same recording is also sent to `stt` as a file, it is transcribed twice: use only one of the two ways.

## Usage
Requires `ffmpeg` in the `PATH` and an MQTT 5 broker (alfred-core 0.5).

```shell
make models
cargo run --release
```

Paths in `config.toml` are relative to the working directory. Use `RUST_LOG=debug` to see the logs.
