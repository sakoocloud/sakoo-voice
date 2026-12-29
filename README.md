# sakoo-voice

Speech to text over HTTP for Persian and English. It runs [tinyasr](https://github.com/dkaraush/tinyasr) on the CPU,
with its models inside the image. SakooCloud uses it for the voice input of its console.

- Persian speech keeps the English words said in it. A recording that is clearly English goes to the English model.
- Nothing is stored and nothing that was said is logged. It makes no outgoing connections.

## Run

```bash
docker build -t sakoo-voice .
docker run --rm -p 8080:8080 --read-only --tmpfs /tmp sakoo-voice
curl --data-binary @speech.webm 'http://localhost:8080/v1/transcriptions?format=webm'
# {"language":"fa","seconds":9.0,"text":"..."}
```

It has no authentication: keep it on a private network.

## API

`POST /v1/transcriptions?format=webm|mp4|ogg`, the recording as body, at most 3 MiB. What comes after 150 seconds is not read.

| Header | |
| --- | --- |
| `x-phrases` | optional: up to 60 names the speaker may use, a percent-encoded JSON array of strings |

The answer is `{ text, language, seconds }`; `text` is empty when nobody spoke. An error is `{ error }`: 400 `empty`,
`unreadable` or `bad_phrases`, 413 `too_large`, 415 `unsupported_format`, 422 `undecodable`, 503 `busy`, 500 `failed`.

`GET /health` answers 200 once the models are loaded.

| Setting | Default | |
| --- | --- | --- |
| `PORT` | 8080 | |
| `WORKERS` | 2 | recordings at the same time |
| `THREADS` | 2 | threads for each recording |

## Licence

GPL-3.0-or-later, like tinyasr and its models. Voice activity detection is Silero VAD (MIT). ffmpeg comes from Alpine Linux.
