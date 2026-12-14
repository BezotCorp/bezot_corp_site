use oxc_ast::ast::{
    CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression, ImportDeclaration,
    ImportExpression, TSExternalModuleReference, TSImportType,
};
use oxc_ast_visit::{Visit, walk};
use oxc_str::JSStr;

/// Collects every module specifier a parsed TypeScript file refers to:
/// `import … from`, `import "x"`, `export … from`, `import x = require("x")`,
/// `import("x")`, `require("x")` and `import("x")` types. Specifiers that are
/// not literal strings cannot be resolved statically and are not collected.
pub(crate) struct ModuleSpecifierCollector {
    specifiers: Vec<String>,
}

impl ModuleSpecifierCollector {
    pub(crate) fn new() -> Self {
        Self {
            specifiers: Vec::new(),
        }
    }

    pub(crate) fn into_specifiers(self) -> Vec<String> {
        self.specifiers
    }

    fn collect_specifier(&mut self, specifier: JSStr<'_>) {
        if let Some(specifier) = specifier.as_str() {
            self.specifiers.push(specifier.to_string());
        }
    }

    fn collect_expression(&mut self, expression: &Expression<'_>) {
        match expression {
            Expression::StringLiteral(literal) => self.collect_specifier(literal.value),
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                if let [quasi] = template.quasis.as_slice()
                    && let Some(cooked) = quasi.value.cooked
                {
                    self.collect_specifier(cooked);
                }
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for ModuleSpecifierCollector {
    fn visit_import_declaration(&mut self, declaration: &ImportDeclaration<'a>) {
        self.collect_specifier(declaration.source.value);
        walk::walk_import_declaration(self, declaration);
    }

    fn visit_export_from_declaration(&mut self, declaration: &ExportFromDeclaration<'a>) {
        self.collect_specifier(declaration.source.value);
        walk::walk_export_from_declaration(self, declaration);
    }

    fn visit_export_all_declaration(&mut self, declaration: &ExportAllDeclaration<'a>) {
        self.collect_specifier(declaration.source.value);
        walk::walk_export_all_declaration(self, declaration);
    }

    fn visit_import_expression(&mut self, expression: &ImportExpression<'a>) {
        self.collect_expression(&expression.source);
        walk::walk_import_expression(self, expression);
    }

    fn visit_ts_external_module_reference(&mut self, reference: &TSExternalModuleReference<'a>) {
        self.collect_specifier(reference.expression.value);
        walk::walk_ts_external_module_reference(self, reference);
    }

    fn visit_ts_import_type(&mut self, import_type: &TSImportType<'a>) {
        self.collect_specifier(import_type.source.value);
        walk::walk_ts_import_type(self, import_type);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if call.is_require_call()
            && let Some(argument) = call
                .arguments
                .first()
                .and_then(|argument| argument.as_expression())
        {
            self.collect_expression(argument);
        }
        walk::walk_call_expression(self, call);
    }
}
