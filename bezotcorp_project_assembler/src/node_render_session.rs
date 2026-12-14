use std::{
    env,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use bezotcorp_site_common::invalid_data;
use serde_json::{Value, json};

use crate::rendered_route::RenderedRoute;

/// What Node.js executes: loading the compiled server bundle and answering one
/// JSON request per line with the site runtime's own functions. It owns no
/// decision: which routes exist, in which order, what a failure means and what
/// is written are all decided by the assembler. The bundle's `console` output
/// goes to stderr so stdout carries only the protocol.
const DEFAULT_TIMEOUT_SECONDS: u64 = 120;
const TIMEOUT_VARIABLE: &str = "BEZOTCORP_RENDER_TIMEOUT_SECONDS";

const RENDER_DRIVER: &str = r#"
import { createInterface } from 'node:readline';

const reply = (message) => process.stdout.write(JSON.stringify(message) + '\n');
console.log = console.info = console.debug = console.error;

let server;
try {
  server = await import(process.argv[1]);
  reply({ ready: true });
} catch (error) {
  reply({ error: String((error && error.stack) || error) });
  process.exit(1);
}

for await (const line of createInterface({ input: process.stdin })) {
  try {
    const request = JSON.parse(line);

    if (request.op === 'routes') {
      reply({ paths: server.getPrerenderRoutes().map((route) => route.path) });
    } else {
      const { appHtml, seo, status, route } = server.render(request.path);
      reply({
        path: request.path,
        appHtml,
        status,
        kind: route.kind,
        locale: route.locale,
        entryId: route.entryId ?? null,
        seo,
      });
    }
  } catch (error) {
    reply({ error: String((error && error.stack) || error) });
  }
}
"#;

/// A single Node.js process that renders every route of the compiled site.
/// The process is always reaped: on success by `finish`, otherwise when the
/// session is dropped.
pub(crate) struct NodeRenderSession {
    child: Child,
    stdin: Option<ChildStdin>,
    replies: Receiver<io::Result<String>>,
    timeout: Duration,
}

impl NodeRenderSession {
    pub(crate) fn start(working_directory: &Path, server_entry: &Path) -> io::Result<Self> {
        let timeout = render_timeout()?;

        let mut child = Command::new("node")
            .args(["--input-type=module", "--eval", RENDER_DRIVER, "--"])
            .arg(server_entry_url(server_entry)?)
            .current_dir(working_directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| {
                io::Error::new(error.kind(), format!("could not start node: {error}"))
            })?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take().map(BufReader::new);
        let (Some(stdin), Some(stdout)) = (stdin, stdout) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("could not open the node pipes"));
        };

        let (sender, replies) = mpsc::sync_channel(1);

        thread::spawn(move || {
            for line in stdout.lines() {
                let failed = line.is_err();

                if sender.send(line).is_err() || failed {
                    break;
                }
            }
        });

        let mut session = Self {
            child,
            stdin: Some(stdin),
            replies,
            timeout,
        };
        let reply = session.read_reply()?;

        if reply.get("ready").and_then(Value::as_bool) != Some(true) {
            return Err(invalid_data("node did not confirm renderer initialization"));
        }

        Ok(session)
    }

    pub(crate) fn prerender_paths(&mut self) -> io::Result<Vec<String>> {
        let reply = self.request(&json!({ "op": "routes" }))?;

        serde_json::from_value(reply["paths"].clone())
            .map_err(|error| invalid_data(format!("the renderer returned invalid routes: {error}")))
    }

    pub(crate) fn render(&mut self, path: &str) -> io::Result<RenderedRoute> {
        let reply = self.request(&json!({ "op": "render", "path": path }))?;

        serde_json::from_value(reply).map_err(|error| {
            invalid_data(format!(
                "route \"{path}\" has an invalid render result: {error}"
            ))
        })
    }

    /// Ends the conversation and checks that Node.js exits cleanly.
    pub(crate) fn finish(mut self) -> io::Result<()> {
        self.stdin = None;
        let started = Instant::now();

        let status = loop {
            if let Some(status) = self.child.try_wait()? {
                break status;
            }

            if started.elapsed() >= self.timeout {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "node did not exit within the render timeout",
                ));
            }

            thread::sleep(Duration::from_millis(20));
        };

        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("node exited with {status}")))
        }
    }

    fn request(&mut self, request: &Value) -> io::Result<Value> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::other("the render session is closed"))?;

        writeln!(stdin, "{request}")?;
        stdin.flush()?;

        self.read_reply()
    }

    fn read_reply(&mut self) -> io::Result<Value> {
        let line = match self.replies.recv_timeout(self.timeout) {
            Ok(line) => line?,
            Err(RecvTimeoutError::Timeout) => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "node did not answer within the render timeout",
                ));
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(io::Error::other("node stopped answering"));
            }
        };

        let reply: Value = serde_json::from_str(&line)
            .map_err(|error| invalid_data(format!("node returned an invalid reply: {error}")))?;

        match reply.get("error").and_then(Value::as_str) {
            Some(message) => Err(io::Error::other(format!("render failed: {message}"))),
            None => Ok(reply),
        }
    }
}

impl Drop for NodeRenderSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn render_timeout() -> io::Result<Duration> {
    let seconds = match env::var(TIMEOUT_VARIABLE) {
        Ok(value) => value
            .parse::<u64>()
            .ok()
            .filter(|seconds| *seconds > 0)
            .ok_or_else(|| {
                invalid_data(format!("{TIMEOUT_VARIABLE} must be a positive integer"))
            })?,
        Err(env::VarError::NotPresent) => DEFAULT_TIMEOUT_SECONDS,
        Err(error) => return Err(invalid_data(error)),
    };

    Ok(Duration::from_secs(seconds))
}

fn server_entry_url(server_entry: &Path) -> io::Result<String> {
    url::Url::from_file_path(server_entry)
        .map(String::from)
        .map_err(|()| {
            invalid_data(format!(
                "{} is not an absolute path",
                server_entry.display()
            ))
        })
}
