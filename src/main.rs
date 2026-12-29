//! Speech to text over HTTP, for one recording at a time: Persian (with English words in it) or English.
//! Neither the sound nor the text is stored or logged.

mod audio;
mod recognizer;
mod request;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

use recognizer::Recognizer;

/// Recordings that may wait for a free worker. The caller hears "busy" sooner than its own timeout.
const WAITING: usize = 8;

type Failure = (u16, &'static str);

fn main() {
    let workers = number("WORKERS", 2);
    let recognizer = Arc::new(Recognizer::load(&setting("MODELS_DIR", "/models"), number("THREADS", 2)).expect("the models do not load"));
    let server = Server::http(("0.0.0.0", number("PORT", 8080) as u16)).expect("the port is taken");

    let (queue, waiting) = sync_channel::<Request>(WAITING);
    let waiting = Arc::new(Mutex::new(waiting));
    for _ in 0..workers {
        let (waiting, recognizer) = (waiting.clone(), recognizer.clone());
        std::thread::spawn(move || {
            loop {
                let next = waiting.lock().unwrap().recv();
                let Ok(request) = next else { return };
                answer(request, &recognizer);
            }
        });
    }
    println!("ready workers={workers}");

    // The health check is answered here, so it does not wait behind recordings.
    for request in server.incoming_requests() {
        match (request.method(), request.url().split('?').next()) {
            (Method::Get, Some("/health")) => respond(request, 200, &json!({ "status": "ok" })),
            (Method::Post, Some("/v1/transcriptions")) => {
                if let Err(TrySendError::Full(request) | TrySendError::Disconnected(request)) = queue.try_send(request) {
                    respond(request, 503, &json!({ "error": "busy" }));
                }
            }
            _ => respond(request, 404, &json!({ "error": "not_found" })),
        }
    }
}

fn answer(mut request: Request, recognizer: &Recognizer) {
    let started = Instant::now();
    let result = catch_unwind(AssertUnwindSafe(|| transcribe(&mut request, recognizer))).unwrap_or(Err((500, "failed")));
    let ms = started.elapsed().as_millis();
    match result {
        Ok(body) => {
            println!("transcribed ms={ms} seconds={} language={} silent={}", body["seconds"], body["language"], body["text"] == "");
            respond(request, 200, &body);
        }
        Err((status, error)) => {
            println!("refused ms={ms} status={status} error={error}");
            respond(request, status, &json!({ "error": error }));
        }
    }
}

fn transcribe(request: &mut Request, recognizer: &Recognizer) -> Result<Value, Failure> {
    let format = request::format(request.url()).ok_or((415, "unsupported_format"))?;
    let phrases = request::phrases(header(request, "x-phrases")).ok_or((400, "bad_phrases"))?;
    let file = request::body(request.as_reader())?;
    let samples = audio::decode(&file, format)?;
    let transcript = recognizer.transcribe(&samples, &phrases)?;
    let seconds = samples.len() as f64 / f64::from(tinyasr::SAMPLE_RATE);
    Ok(json!({ "text": transcript.text, "language": transcript.language, "seconds": (seconds * 10.0).round() / 10.0 }))
}

fn header<'r>(request: &'r Request, name: &'static str) -> Option<&'r str> {
    request.headers().iter().find(|header| header.field.equiv(name)).map(|header| header.value.as_str())
}

fn respond(request: Request, status: u16, body: &Value) {
    let json = Header::from_bytes("content-type", "application/json; charset=utf-8").expect("a constant header");
    // The caller may be gone: nobody is left to tell.
    let _ = request.respond(Response::from_string(body.to_string()).with_status_code(status).with_header(json));
}

fn setting(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

fn number(name: &str, default: usize) -> usize {
    std::env::var(name).map_or(default, |value| value.parse().unwrap_or_else(|_| panic!("{name} must be a number")))
}
