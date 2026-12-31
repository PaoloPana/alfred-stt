# alfred-stt

Alfred module that transcribes audio locally, using [TinyASR](https://github.com/dkaraush/tinyasr).

- Listens to `stt`: an `Audio` message (payload: path of the audio file) is answered with a `Text` message;
  any other message is forwarded unchanged to its response topic
- Sends the events `event.stt.stt_started` and `event.stt.stt_ended`

### Audio streams
`StreamAudio` messages sent to `stt` are transcribed as they arrive. The payload of each chunk is binary: 16 kHz, mono,
16 bit little endian PCM. All the chunks of a stream have the same `stream_id`, and the last one has `is_final` set (its
payload can be empty).

The text is sent in `StreamText` chunks with the same `stream_id` of the audio, as soon as some words are definitive
(usually at a pause). They have to be concatenated as they are, and the last one has `is_final` set. They are sent:

- to the response topic of the audio chunks, if there is one
- with the event `event.stt.transcript`

At the end of the audio the event `event.stt.transcribed` carries the whole text, in a `Text` message.

A stream without new chunks for 30 seconds is considered lost: it is dropped, and only `event.stt.stt_ended` is sent.

Without `stt_language` the language is detected on the whole audio, so all the text arrives at the end.

## Usage
Requires `ffmpeg` in the `PATH` and an MQTT 5 broker (alfred-core 0.5).

```shell
make models
cargo run --release
```

Paths in `config.toml` are relative to the working directory. Use `RUST_LOG=debug` to see the logs.
