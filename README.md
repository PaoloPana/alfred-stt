# alfred-stt

Alfred module that transcribes audio locally, using [TinyASR](https://github.com/dkaraush/tinyasr).
It is the offline alternative to `alfred-openai-stt`: run only one of the two, they listen to the same topic.

- Listens to `stt`: an `Audio` message (payload: path of the audio file) is answered with a `Text` message;
  any other message is forwarded unchanged to its response topic
- Sends the events `event.stt.stt_started` and `event.stt.stt_ended`

## Usage
Requires `ffmpeg` in the `PATH` and an MQTT 5 broker (alfred-core 0.5).

```shell
make models
cargo run --release
```

Paths in `config.toml` are relative to the working directory. Use `RUST_LOG=debug` to see the logs.
