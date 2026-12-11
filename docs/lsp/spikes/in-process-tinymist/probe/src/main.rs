//! Runs tinymist's language server on a thread of this process and drives one
//! session over in-memory pipes: initialize, didOpen, hover, shutdown, exit.

use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sync_ls::transport::io_transport;
use sync_ls::{Connection, LspBuilder, LspClientRoot, LspMessage, Message, MessageKind};
use tinymist::{CompileFontArgs, RegularInit, ServerState};

const URI: &str = "file:///tmp/probe/a.typ";
const TEXT: &str = "#let x = 1\n#x";

fn main() -> anyhow::Result<()> {
    // Proves rheo-core (and with it rheo's typst) is linked into this binary.
    eprintln!("linked {}", std::any::type_name::<rheo_core::RheoConfig>());

    tinymist::init_log(tinymist::InitLogOpts {
        verbose: false,
        filter: None,
        output: None,
    })?;

    let (server_in, mut client_out) = std::io::pipe()?;
    let (mut client_in, server_out) = std::io::pipe()?;

    let server = std::thread::spawn(move || -> anyhow::Result<()> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;
        let (lsp_tx, lsp_rx, io_threads) = io_transport(
            MessageKind::Lsp,
            || BufReader::new(server_in),
            || server_out,
        );
        // sync-ls has no public constructor for a Connection over caller-owned
        // channels; `channel()` supplies the event loop pair, and its pub
        // `lsp` fields are swapped for the io transport's.
        let mut conn = Connection::<Message>::channel();
        conn.sender.lsp = lsp_tx;
        conn.receiver.lsp = lsp_rx;
        let conn: Connection<LspMessage> = conn.into();

        let client = LspClientRoot::new(runtime.handle().clone(), conn.sender);
        ServerState::install_lsp(LspBuilder::new(
            RegularInit {
                client: client.weak().to_typed(),
                font_opts: CompileFontArgs::default(),
                exec_cmds: Vec::new(),
            },
            client.weak(),
        ))
        .build()
        .start(conn.receiver, false)?;
        drop(client);
        io_threads.join_write()?;
        Ok(())
    });

    let (msg_tx, msg_rx) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(&mut client_in);
        while let Some(msg) = read_frame(&mut reader) {
            if msg_tx.send(msg).is_err() {
                break;
            }
        }
    });

    let mut session = Session {
        out: &mut client_out,
        inbox: msg_rx,
    };
    let started = Instant::now();

    let init = session.request(
        1,
        "initialize",
        json!({
            "processId": null,
            "rootUri": "file:///tmp/probe",
            "capabilities": {
                "textDocument": { "hover": { "contentFormat": ["markdown", "plaintext"] } }
            },
            "initializationOptions": {},
        }),
    )?;
    println!("initialize ({:?}): {init:#}", started.elapsed());

    session.notify("initialized", json!({}))?;
    session.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": URI, "languageId": "typst", "version": 1, "text": TEXT } }),
    )?;

    let hover_at = Instant::now();
    let hover = session.request(
        2,
        "textDocument/hover",
        json!({ "textDocument": { "uri": URI }, "position": { "line": 1, "character": 1 } }),
    )?;
    println!("hover ({:?}): {hover:#}", hover_at.elapsed());

    let shutdown = session.request(3, "shutdown", Value::Null)?;
    println!("shutdown: {shutdown:#}");
    session.notify("exit", Value::Null)?;

    match server.join() {
        Ok(res) => println!("server thread exited: {res:?}"),
        Err(_) => println!("server thread panicked"),
    }
    println!("total session: {:?}", started.elapsed());
    Ok(())
}

struct Session<'a, W: Write> {
    out: &'a mut W,
    inbox: mpsc::Receiver<Value>,
}

impl<W: Write> Session<'_, W> {
    fn send(&mut self, msg: Value) -> anyhow::Result<()> {
        let body = msg.to_string();
        write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        self.out.flush()?;
        Ok(())
    }

    fn notify(&mut self, method: &str, params: Value) -> anyhow::Result<()> {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }))
    }

    /// Sends a request and waits for its response, answering any
    /// server-to-client request with `null` and printing notifications.
    fn request(&mut self, id: u64, method: &str, params: Value) -> anyhow::Result<Value> {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let msg = self.inbox.recv_timeout(Duration::from_secs(30))?;
            match (msg.get("id"), msg.get("method")) {
                (Some(rid), None) if rid == &json!(id) => return Ok(msg),
                (Some(rid), Some(m)) => {
                    println!("  <- server request {m}");
                    let rid = rid.clone();
                    self.send(json!({ "jsonrpc": "2.0", "id": rid, "result": null }))?;
                }
                (None, Some(m)) => println!("  <- notification {m}"),
                _ => println!("  <- unmatched {msg}"),
            }
        }
    }
}

fn read_frame(reader: &mut impl BufRead) -> Option<Value> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length: ") {
            len = v.parse::<usize>().ok();
        }
    }
    let mut buf = vec![0; len?];
    reader.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}
