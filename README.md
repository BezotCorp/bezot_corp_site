# BezotCorp Site

Official website for BezotCorp.

## Architecture

The repository separates authored inputs from disposable assembly outputs:

- `site/src/` contains the React application and its stable runtime contracts.
- `site/content/` contains indexed JSON content.
- `bezotcorp_project_assembler/` validates and assembles those inputs, finalizes the
  production files and checks them.
- `libraries/common/` holds the shared data contracts, the block dataset and the content
  validation rules used by the assembler, the studio and the editorial AI.
- `libraries/common_graph/` holds the organizational graph kept in TypeDB: its schema, and the
  operations on organizations, contracts, assignments and authorizations. See
  [libraries/common_graph/README.md](libraries/common_graph/README.md).
- `bezotcorp_workforce/` runs the collaborators, human and artificial, of the organizations
  described in that graph. See
  [bezotcorp_workforce/docs/organizational-model.md](bezotcorp_workforce/docs/organizational-model.md).
- `libraries/filesystem/` and `libraries/communication/` are the technical libraries every
  executable uses for file access and for HTTP, processes and inter-process
  communication. They know nothing about the site, depend on neither each other
  nor `common`, and are meant to be extractable into repositories of their own.
  See [libraries/filesystem/README.md](libraries/filesystem/README.md) and
  [libraries/communication/README.md](libraries/communication/README.md) for their guarantees and
  limits.
- `site/prebuild/` is the complete generated TypeScript project.
- `site/prebuild/dist/` is the deployable static website.

Code under `site/src/` must never import `assembled`, `generated`, `prebuild`, or
other build-layer modules. The Rust assembler generates the concrete content,
block registry, and client/server entrypoints under `site/prebuild/assembled/`.

See [docs/site-assembly.md](docs/site-assembly.md) for the ownership boundaries.

## Executables

`bezotcorp_project_assembler`, `bezotcorp_project_studio_core`,
`bezotcorp_project_studio_ui` and `bezotcorp_project_editorial_ai` are independent
executables. None of them depends on the repository they were built from: they
receive the project to work on as an argument (a path relative to the current
directory) and embed the resources they need (the block dataset is compiled into
the binary).

An executable that needs another one looks it up in this order: the file named
by an environment variable, the executable next to itself, then `PATH`.

| Needs                                      | Environment variable             | Executable                       |
| ------------------------------------------ | -------------------------------- | -------------------------------- |
| assembler (from studio core)               | `BEZOTCORP_PROJECT_ASSEMBLER`    | `bezotcorp_project_assembler`    |
| studio core (from studio UI, editorial AI) | `BEZOTCORP_PROJECT_STUDIO_CORE`  | `bezotcorp_project_studio_core`  |
| editorial AI (from studio UI)              | `BEZOTCORP_PROJECT_EDITORIAL_AI` | `bezotcorp_project_editorial_ai` |

Build them once, in release mode, and run them from the same directory, or put
them in `PATH`, or export the variables:

```sh
for crate in bezotcorp_project_assembler bezotcorp_project_studio_core; do
  cargo build --release --manifest-path "$crate/Cargo.toml"
done
export BEZOTCORP_PROJECT_ASSEMBLER=/path/to/bezotcorp_project_assembler   # the file cargo built
```

Outside the executables themselves, the assembler needs `node` and `pnpm`, and
the studio core needs `git` and `gh` to publish content. They are looked up the
same way, through `BEZOTCORP_NODE`, `BEZOTCORP_PNPM`, `BEZOTCORP_GIT` and
`BEZOTCORP_GH`. An environment variable that names a file which does not exist
is an error, not a silent fallback to `PATH`.

## Development

Rust, Node.js, and pnpm are required.

```sh
bezotcorp_project_studio_core site dev
```

The studio core executable is the public entrypoint. It creates the initial
prebuild, installs its dependencies, prepares the final site, runs the same
checks as `production`, and starts Vite Preview from the prebuild.

Do not edit `site/prebuild/`; it is disposable assembler output.

## Production

```sh
bezotcorp_project_assembler site production
```

The assembler (also reachable through `bezotcorp_project_studio_core site
production`) refreshes `site/content/versions.json`, creates a self-contained prebuild, prepares the final
site, renders every published route with React, finalizes the production files
(HTML documents, metadata, structured data, sitemap, feeds, `robots.txt`,
`.htaccess`, 404 page) in Rust, and executes the dist, sitemap, publication,
SEO, HTML structure, accessibility, and reference checks.

The deployable output is `site/prebuild/dist/`. In CI, deployment happens only
after this command succeeds.

`bezotcorp_project_assembler site versions` refreshes `site/content/versions.json`
alone (latest versions and changelogs of the published tools). It never fails the
caller: without network, or when a registry does not answer, the committed
values are kept, and `VERSIONS_OFFLINE=1` skips the network entirely. The
pre-commit hook and the release-watching workflow use it.

## Content

Content indexes and documents live under `site/content/`. Block definitions,
field rules, placement rules, runtime ownership, and React component mappings
live in `libraries/common/datasets/blocks.ron`.

The Rust assembler rejects unknown blocks, unknown properties, invalid property
types, forbidden runtime blocks, invalid placement, and invalid cardinality
before writing the prebuild.
