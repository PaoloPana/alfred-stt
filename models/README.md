# TinyASR models

The speech is recognized locally with [TinyASR](https://github.com/dkaraush/tinyasr) (Apache-2.0).
`make models` downloads here the files of the default `config.toml`:

- `en-es-it-pt.tzf.gz`: speech recognition (English, Spanish, Italian, Portuguese)
- `silero_vad.onnx.gz`: voice activity detection
- `tinylid.bin.gz`: language detection, used only if `stt_language` is empty

For other languages put here another pack from the
[TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR/tree/main/models) and set it as `stt_model`.
