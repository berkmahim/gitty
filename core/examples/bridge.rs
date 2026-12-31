//! Development only: serves the core over localhost so the interface can run in a normal browser.
//! cargo run -p gitty-core --example bridge
use std::sync::Arc;
fn main() {
    gitty_core::git::adopt_shell_path();
    let app = Arc::new(gitty_core::App::new(None));
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:7421").unwrap());
    println!("bridge on 7421");
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let (server, app) = (server.clone(), app.clone());
            std::thread::spawn(move || loop {
                let Ok(mut rq) = server.recv() else { break };
                // The custom header forces a CORS preflight, so other sites cannot call this.
                if !rq.headers().iter().any(|h| h.field.equiv("X-Gitty")) {
                    let _ = rq.respond(tiny_http::Response::empty(403));
                    continue;
                }
                let v: serde_json::Value = serde_json::from_reader(rq.as_reader()).unwrap_or_default();
                let r = app.call(v["cmd"].as_str().unwrap_or(""), &v["args"]);
                let (code, body) = match r {
                    Ok(v) => (200, v.to_string()),
                    Err(e) => (500, serde_json::to_string(&e).unwrap()),
                };
                let _ = rq.respond(tiny_http::Response::from_string(body).with_status_code(code));
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
}
