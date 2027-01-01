use std::{env, io, path::Path, time::Duration};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_communication::{Error, JsonSession, ProcessCommand, block_on};
use serde_json::{Value, json};

use crate::{external_command::node_executable, rendered_route::RenderedRoute};

/// What Node.js executes: loading the compiled server bundle and answering one
/// JSON request per line with the site runtime's own functions. It owns no
/// decision: which routes exist, in which order, what a failure means and what
/// is written are all decided by the assembler. The bundle's `console` output
/// goes to stderr so stdout carries only the protocol.
const DEFAULT_TIMEOUT_SECONDS: u64 = 120;
/// A rendered route is one HTML document and its metadata.
const MAXIMUM_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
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
    session: JsonSession,
}

impl NodeRenderSession {
    pub(crate) fn start(working_directory: &Path, server_entry: &Path) -> io::Result<Self> {
        let timeout = render_timeout()?;
        let command = ProcessCommand::new(node_executable()?)
            .args(["--input-type=module", "--eval", RENDER_DRIVER, "--"])
            .arg(server_entry_url(server_entry)?)
            .current_dir(working_directory);

        let (session, ready) = block_on(async {
            let mut session = JsonSession::start(&command, timeout, MAXIMUM_MESSAGE_BYTES)?;
            let ready: Value = session.receive().await?;

            Ok((session, ready))
        })
        .map_err(render_error)?;

        check_reply(&ready)?;

        if ready.get("ready").and_then(Value::as_bool) != Some(true) {
            return Err(invalid_data("node did not confirm renderer initialization"));
        }

        Ok(Self { session })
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
    pub(crate) fn finish(self) -> io::Result<()> {
        block_on(self.session.finish()).map_err(render_error)
    }

    fn request(&mut self, request: &Value) -> io::Result<Value> {
        let reply: Value = block_on(self.session.request(request)).map_err(render_error)?;

        check_reply(&reply)?;

        Ok(reply)
    }
}

/// A reply carrying an `error` is the renderer reporting a failure of its own.
fn check_reply(reply: &Value) -> io::Result<()> {
    match reply.get("error").and_then(Value::as_str) {
        Some(message) => Err(io::Error::other(format!("render failed: {message}"))),
        None => Ok(()),
    }
}

fn render_error(error: Error) -> io::Error {
    match error {
        Error::Timeout => io::Error::new(
            io::ErrorKind::TimedOut,
            "node did not answer within the render timeout",
        ),
        Error::ChannelClosed => io::Error::other("node stopped answering"),
        Error::ProcessFailed(status) => io::Error::other(format!("node exited with {status}")),
        Error::Json(error) => invalid_data(format!("node returned an invalid reply: {error}")),
        error => {
            let error = io::Error::from(error);

            io::Error::new(error.kind(), format!("could not run node: {error}"))
        }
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
