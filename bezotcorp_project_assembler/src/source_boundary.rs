use std::{io, path::Path};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};
use oxc_allocator::Allocator;
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::module_specifier_collector::ModuleSpecifierCollector;
use crate::project_snapshot::ProjectSnapshot;

/// Directories the authored source must not contain: their content belongs to
/// the assembler-owned prebuild. They are forbidden even when empty.
const FORBIDDEN_SOURCE_DIRECTORIES: [&str; 3] =
    ["src/generated", "src/assembled", "src/composition"];

/// Layers the authored source must not import from.
const FORBIDDEN_LAYERS: [&str; 5] = ["assembled", "composition", "dist", "generated", "prebuild"];

/// Keeps the authored source (`src/`) independent from assembly outputs.
pub(crate) struct SourceBoundary;

impl SourceBoundary {
    pub(crate) fn validate(snapshot: &ProjectSnapshot) -> io::Result<()> {
        let project = Directory::open(&snapshot.project_root)?;
        let mut violations = Vec::new();

        for directory in FORBIDDEN_SOURCE_DIRECTORIES {
            if project
                .entry_kind(&RelativePath::new(directory)?)?
                .is_some()
            {
                violations.push(format!(
                    "{directory}/ is forbidden: generated or composition code must live in the assembler-owned prebuild, not in site/src"
                ));
            }
        }

        for file in &snapshot.files {
            let Some(source_type) = typescript_source_type(&file.relative_path) else {
                continue;
            };

            let source = File::read_string(&project, &RelativePath::new(&file.relative_path)?)?;

            for specifier in module_specifiers(&file.relative_path, &source, source_type)? {
                let forbidden = specifier
                    .split('/')
                    .filter(|segment| !segment.is_empty() && *segment != ".." && *segment != ".")
                    .find(|segment| FORBIDDEN_LAYERS.contains(segment));

                if let Some(layer) = forbidden {
                    violations.push(format!(
                        "{} imports forbidden layer \"{layer}\" through \"{specifier}\"",
                        file.relative_path
                    ));
                }
            }
        }

        if violations.is_empty() {
            Ok(())
        } else {
            Err(invalid_data(format!(
                "Source boundary checks failed:\n- {}",
                violations.join("\n- ")
            )))
        }
    }
}

/// Parses `source` as TypeScript and returns what it imports. A file that does
/// not parse cannot be checked, which is itself an error.
fn module_specifiers(
    relative_path: &str,
    source: &str,
    source_type: SourceType,
) -> io::Result<Vec<String>> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();

    if parsed.fatal_error || parsed.diagnostics.has_errors() {
        let details = parsed
            .diagnostics
            .errors()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");

        return Err(invalid_data(format!(
            "{relative_path} cannot be analysed, it is not valid TypeScript: {details}"
        )));
    }

    let mut collector = ModuleSpecifierCollector::new();
    collector.visit_program(&parsed.program);

    Ok(collector.into_specifiers())
}

fn typescript_source_type(relative_path: &str) -> Option<SourceType> {
    let in_source = relative_path.starts_with("src/");
    let is_typescript = matches!(
        Path::new(relative_path)
            .extension()
            .and_then(|extension| extension.to_str()),
        Some("ts" | "tsx")
    );

    if in_source && is_typescript {
        SourceType::from_path(relative_path).ok()
    } else {
        None
    }
}
