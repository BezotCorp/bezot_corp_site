# Communication

Portable communication primitives for HTTP, process execution and
structured inter-process communication.

The library is independent of application-specific protocols and other
BezotCorp libraries.

## HTTP

- Reusable asynchronous HTTP clients.
- Explicit connection and request deadlines.
- Bounded response bodies, including chunked responses.
- Typed JSON serialization and deserialization.
- Explicit HTTP status handling.
- Automatic redirects disabled.
- Clients that honor the proxy settings of the environment, or never use a
  proxy, for services on the same machine.
- The header types used by the API are re-exported.

## Processes

- Native executable arguments and environment variables.
- Explicit executable discovery.
- Inherited terminal execution.
- Concurrent input and output handling.
- Independent stdout and stderr size limits.
- Process deadlines and direct child termination.

Commands are executed without an implicit shell. Applications remain
responsible for validating executable names, arguments and environment
variables before execution.

## Inter-process communication

JSON sessions implement sequential newline-delimited request/reply
communication over standard input and standard output.

A single deadline covers both writing the request and receiving its reply.
Incoming messages are bounded during framing.

A failed or cancelled exchange invalidates the session. A new session
must be established before further communication.

Standard error is reserved for diagnostics.

## Runtime

Asynchronous operations require a Tokio runtime with I/O and time enabled.

Applications may use an existing runtime or establish one at their
execution boundary. The library does not create a runtime for every
operation.

## Scope and guarantees

Ordinary commands manage their direct child processes.
Managed services additionally own an operating-system process group
on Unix or a Job Object on Windows, subject to the limitations
described below.

Output limits bound accumulated response data, not total process or
transport memory consumption.

Outgoing JSON is serialized before its size is checked.

The caller is responsible for application-level message schemas,
authentication, authorization and protocol semantics.

## Validation

The production API is exercised by integration tests. HTTP tests use a local
server and require no external service. Proxy behavior is tested by running the
test binary again with a proxy that nothing listens on.

No CI matrix of this library exists, and platform behavior other than Linux is
not verified by this repository.

## Persistent services

Ordinary commands inherit their existing process group.

Managed services explicitly create an isolated process group
on Unix or a Job Object on Windows. The service handle owns
the corresponding process lifecycle.

A service started by an application that is itself a service, or that must
stay stoppable by one, should not create groups of its own: only the outermost
process should be a managed service, and everything it runs through ordinary
commands then belongs to its group.

Explicit shutdown terminates the group and waits for completion.
Dropping the handle requests termination without waiting.

Processes that deliberately escape their operating-system group
are outside this guarantee.

Synchronous applications can reuse the library runtime through
`block_on`. Asynchronous applications should use the asynchronous
API directly.
