# Site assembly boundaries

## Pipeline

```text
site/src + site/content + site configuration
                    |
                    v
       bezotcorp_project_assembler
                    |
                    v
          site/prebuild
                    |
                    v
        TypeScript + Vite + SSR
                    |
                    v
       site/prebuild/dist
```

The assembler is the operational entrypoint. Its public commands intentionally
match the historical site interface: `production` prepares and checks the final
site output, and `dev` runs that same final-site preparation before starting
Vite Preview from the assembled prebuild.

## Authored source

`site/src/` owns the application behavior and presentation:

- React components and layouts;
- routing and SEO behavior;
- stable content and runtime contracts;
- the runtime factory that operates on injected content.

It does not own concrete content, a generated singleton, or build entrypoints.
Imports from assembly or build layers are forbidden and checked whenever the
final site is prepared.

## Rust assembler

`bezotcorp_project_assembler/` owns the boundary between authored inputs and an
executable project:

- indexed JSON loading and validation;
- block vocabulary, field types, placement, cardinality, and source ownership;
- mapping block names to authored React components;
- deterministic, split TypeScript content modules;
- client and SSR composition entrypoints;
- source, public assets, content, and build configuration materialization, with
  every copied file tracked as an input (build configuration included);
- incremental output tracking and deletion, with SHA-256 fingerprints;
- preparing the final site and launching Vite Preview from the prebuild.

Every file the assembler reads or writes goes through the filesystem library
from a trusted root: paths taken from authored content are validated as plain
relative paths, symbolic links in the inputs, the prebuild and `dist/` are
rejected, and each generated file is replaced atomically and only when its
content changes. These are per-file guarantees: assembling is not a transaction
over the whole prebuild, and the state is stored last so that an interrupted
assembly is repaired by the next one. pnpm and the Node.js render process run
through the communication library, with explicit deadlines.

The state of the previous assembly is kept in two copies, a binary one and a RON
recovery copy, each replaced atomically but not together. The binary state is
read first; when it is unreadable the RON one is used. A state written before
fingerprints became SHA-256 (version 2) is still read, for the outputs it
recorded, so that no obsolete output is left behind by the migration; the first
assembly after it reprocesses every input and writes a version 3 state.

The assembler does not own React rendering behavior or final bundling. It
connects validated content to authored production code, then delegates
transpilation and bundling to TypeScript and Vite.

## Prebuild

`site/prebuild/` is fully reproducible and must not be edited. It contains:

- copied authored application code;
- copied build support, public assets, and validated source content;
- generated content modules under `assembled/content/`;
- a generated block registry derived from `blocks.ron`;
- generated client and server entrypoints;
- all configuration required to produce `dist/`.

It never contains scripts: the assembler needs none, and never copies any into a
project.

Neither the build nor prerendering reads files outside this directory after
assembly completes.

## Final-site preparation

`prepare final site` is split by what each step needs:

| Step                                                                            | Owner                                                          |
| ------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| install, eslint, `tsc -b`, client and SSR Vite builds                           | pnpm / Vite in the prebuild                                    |
| render every route with React                                                   | Node.js, driven by `bezotcorp_project_assembler` (one process) |
| HTML documents, metadata, JSON-LD, sitemap, RSS, `robots.txt`, `.htaccess`, 404 | `bezotcorp_project_assembler` (Rust)                           |
| source boundaries                                                               | `bezotcorp_project_assembler` (before the prebuild is written) |
| output checks                                                                   | `bezotcorp_project_assembler` (one parsed snapshot of `dist/`) |

### Render protocol

React is only used to turn routes into markup. The assembler starts one Node.js
process, hands it a short inline driver (no script file exists anywhere) and the
URL of the compiled server bundle (`prebuild/dist/server/entry-server.js`), then
talks to it with one JSON message per line:

```text
-> { "op": "routes" }                 <- { "paths": [ "/", "/fr-fr/", ... ] }
-> { "op": "render", "path": "/..." } <- { path, appHtml, status, kind, locale, entryId, seo }
```

The assembler owns the orchestration: it asks for the routes the site runtime
prerenders, renders each of them, then `/404`, and decides what a result means.
It rejects a route rendered twice (`/a` and `/a/` are the same route), a
published route that did not render with status 200, a 404 page that did not
render with status 404, and any route path that would be written outside the
production directory. Nothing is written to `dist/` until every file is known to
be valid. Node.js is stopped whatever the outcome, and `dist/server/` is removed
even when the render fails. There is no manifest file.

Routing, publication status and SEO metadata are decided once, by the site
runtime, and merely consumed by the Rust finalization.

### Output checks

`site/content/site-output-invariants.json` stays the site's own declaration of
what its output must satisfy. The checks read `dist/` once, parse every HTML
file with an HTML parser, and report all violations of all checks together.

### Versions

`content/versions.json` is a versioned fallback of the latest versions and
changelogs of the published tools. `bezotcorp_project_assembler <project> versions`
refreshes it natively (crates.io, the VS Code Marketplace, Open VSX, and each
repository's `CHANGELOG.md`) and writes it only when something changed.
`production` runs the same refresh first and keeps the committed file when it
cannot complete.

### Source boundary

The assembler parses every TypeScript file of `src/` with a real parser and
rejects imports of assembly layers in any syntactic form (`import`, `export …
from`, `import x = require()`, `import()`, `require()`, `import()` types). The
directories `src/generated/`, `src/assembled/` and `src/composition/` are
forbidden even when empty.
