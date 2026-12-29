//! Serves the news for pagu as JSON on GET /news. Nothing here changes anything anywhere.

mod board;
mod sources;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use anyhow::anyhow;
use board::Board;
use tiny_http::{Header, Method, Response, Server};

fn main() -> anyhow::Result<()> {
    let port = std::env::var("PAGU_PORT").unwrap_or("8770".into());
    let server = Server::http(format!("0.0.0.0:{port}")).map_err(|error| anyhow!(error))?;
    let sources = sources::all();
    let names = sources.iter().map(|source| source.name);
    let board = Arc::new(Mutex::new(Board::new(names)));

    for source in sources {
        let board = board.clone();
        thread::spawn(move || watch(source, &board));
    }

    let headers = [
        ("Content-Type", "application/json; charset=utf-8"),
        // Only the app's own page may read this from a browser.
        ("Access-Control-Allow-Origin", "http://tauri.localhost"),
    ]
    .map(|(name, value)| Header::from_bytes(name, value).expect("valid header"));
    for request in server.incoming_requests() {
        let _ = if request.method() != &Method::Get || request.url() != "/news" {
            request.respond(Response::empty(404))
        } else {
            let news = board.lock().unwrap_or_else(PoisonError::into_inner).read();
            let mut response = Response::from_string(news.to_string());
            headers
                .iter()
                .for_each(|header| response.add_header(header.clone()));
            request.respond(response)
        };
    }
    Ok(())
}

fn watch(mut source: sources::Source, board: &Mutex<Board>) {
    loop {
        // One source with surprising data must not stop its loop for good.
        let result = catch_unwind(AssertUnwindSafe(|| (source.collect)()))
            .unwrap_or_else(|_| Err(anyhow!("panicked")));
        if let Err(error) = &result {
            println!("{}: {error:#}", source.name);
        }
        board
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .update(source.name, result.ok());
        thread::sleep(Duration::from_secs(source.seconds));
    }
}
