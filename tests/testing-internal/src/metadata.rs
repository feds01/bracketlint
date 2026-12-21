//! Contains a file metadata builder which is able
//! to parse metadata about a unit test based on the
//! first line of input within the test.

use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::PathBuf,
};

use bl_ast::Dialect;
use bl_lints::{Rule, settings::Level};
use bl_workspace::config::{Layout, Markup};
use itertools::{Itertools, peek_nth};
use quote::{ToTokens, quote};

/// Whether the test should pass or fail, and possibly
/// in the future if `warnings` are allowed within the
/// test result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TestResult {
    /// The test case should fail and output errors. If no
    /// errors are emitted by the run for the stage, this
    /// means that the test did not fail.
    Fail,

    /// The run should not emit any errors or warnings.
    #[default]
    Pass,
}

/// Whether the test should pass or fail, and possibly
/// in the future if `warnings` are allowed within the
/// test result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageKind {
    /// The test should run until the parsing stage.
    Check,

    /// The test should run until the formatting stage.
    #[default]
    Fmt,
}

impl ToTokens for TestResult {
    fn to_tokens(&self, tokens: &mut quote::__private::TokenStream) {
        let item: quote::__private::TokenStream = format!("TestResult::{self:?}").parse().unwrap();
        tokens.extend(item)
    }
}

/// This is a wrapper around a [`Vec<String>`] in order to implement the
/// [`ToTokens`] trait, for use with the [`quote!`] macro.
#[derive(Debug, Clone, Default)]
pub struct TestArgs {
    /// The inner vector of items.
    pub items: Vec<String>,
}

impl TestArgs {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, item: impl Into<String>) {
        self.items.push(item.into())
    }
}

impl FromIterator<String> for TestArgs {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> Self {
        let mut items = Self::new();
        items.items.extend(iter);
        items
    }
}

impl ToTokens for TestArgs {
    fn to_tokens(&self, tokens: &mut quote::__private::TokenStream) {
        let items = self.items.iter().map(|item| {
            format!("String::from({item:?})").parse::<quote::__private::TokenStream>().unwrap()
        });

        tokens.extend(quote! { TestArgs { items: vec![#(#items),*] } });
    }
}

/// How the test should handle warnings, whether to ignore, disallow
/// or compare the warning output with the previous output of the
/// UI test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandleWarnings {
    /// Warnings should just be ignored by the test.
    Ignore,
    /// Compare rendered warnings with the ones saved on
    /// disk. This setting is particularly relevant when
    /// the test is expected to pass.
    #[default]
    Compare,

    /// Warnings should be disallowed, this test should
    /// not emit any warnings (provided that it does not)
    /// fail.
    ///
    /// If the test is expected to fail, this setting is essentially ignored.
    Disallow,
}

impl ToTokens for HandleWarnings {
    fn to_tokens(&self, tokens: &mut quote::__private::TokenStream) {
        let item: quote::__private::TokenStream =
            format!("HandleWarnings::{self:?}").parse().unwrap();
        tokens.extend(item)
    }
}

/// Metadata about a specific test case, derived from the
/// comment at the top of the file if any... if no comment
/// is found, or parsing the comment fails, then the
/// default [TestMetadata] is assumed which means two things:
///
/// - The test should succeed
///
/// - The test runs the entire pipeline
#[derive(Debug, Clone, Default)]
pub struct TestMetadata {
    /// The stage should the test reach before stopping.
    pub stage: StageKind,

    /// How should the test complete, pass or fail.
    pub completion: TestResult,

    /// Arguments that have been supplied to the test case. This is used
    /// to pass specific configuration per test case.
    pub args: TestArgs,

    /// If the test should ignore any emitted warnings.
    ///
    /// - If this setting is specified, and when the `completion` is set to
    ///   [TestResult::Pass], the function will see if any of the reports are
    ///   errors, and then  base this if the run failed.
    ///
    /// - If this settings is specified, abd when the `completion` is set to
    ///   [TestResult::Fail], the handler will ignore any generated `warning`
    ///   reports when comparing the output of the erroneous case. However, a
    ///   test case that produces no errors, but warnings will still fail since
    ///   it did not `fail`.
    pub warnings: HandleWarnings,

    /// A flag that specifies if the test should be skipped, if so the
    /// test will be generated, but will be "ignored" when running.
    pub skip: bool,

    /// The dialect to parse the test case in, instead of picking one from its
    /// extension.
    pub dialect: Option<Dialect>,

    /// What the test case outputs, as a project's `bracketlint.toml` sets it.
    pub markup: Markup,

    /// Where the tags of the blocks go in a test case that outputs text, as a
    /// project's `bracketlint.toml` sets it.
    pub layout: Layout,

    /// The tags that the test case has besides its dialect's own, as a
    /// project's `bracketlint.toml` declares them.
    pub tags: TestArgs,

    /// The filters that the test case has besides its dialect's own, as a
    /// project's `bracketlint.toml` declares them.
    pub filters: TestArgs,

    /// The levels of the rules that the test case sets, e.g.
    /// `unknown-filter:error`, as the `[rules]` of a project's
    /// `bracketlint.toml` do.
    pub rules: TestArgs,
}

impl ToTokens for TestMetadata {
    fn to_tokens(&self, tokens: &mut quote::__private::TokenStream) {
        let TestMetadata {
            stage,
            completion,
            warnings,
            args,
            skip,
            dialect,
            markup,
            layout,
            tags,
            filters,
            rules,
        } = &self;
        let args = args.clone();

        let stage: quote::__private::TokenStream = format!("StageKind::{stage:?}").parse().unwrap();
        let dialect = match dialect {
            Some(dialect) => {
                let dialect: quote::__private::TokenStream =
                    format!("::bl_ast::Dialect::{dialect:?}").parse().unwrap();
                quote!(Some(#dialect))
            }
            None => quote!(None),
        };
        let markup: quote::__private::TokenStream =
            format!("::bl_workspace::config::Markup::{markup:?}").parse().unwrap();
        let layout: quote::__private::TokenStream =
            format!("::bl_workspace::config::Layout::{layout:?}").parse().unwrap();

        tokens.extend(quote! ( TestMetadata {
            completion: #completion,
            stage: #stage,
            warnings: #warnings,
            args: #args,
            skip: #skip,
            dialect: #dialect,
            markup: #markup,
            layout: #layout,
            tags: #tags,
            filters: #filters,
            rules: #rules
        }))
    }
}

#[derive(Debug, Default)]
pub struct TestMetadataBuilder {
    /// Stage that the test should run to
    stage: Option<StageKind>,

    /// Whether the test is expected to pass or fail.
    completion: Option<TestResult>,

    /// Arguments that have been supplied to the test case. This is used
    /// to pass specific configuration per test case.
    args: TestArgs,

    /// Whether the test can ignore warnings.
    warnings: Option<HandleWarnings>,

    /// Whether the test should be skipped.
    skip: bool,

    /// The dialect to parse the test case in.
    dialect: Option<Dialect>,

    /// What the test case outputs.
    markup: Markup,

    /// Where the tags of the blocks go in a test case that outputs text.
    layout: Layout,

    /// The tags that the test case has besides its dialect's own.
    tags: TestArgs,

    /// The filters that the test case has besides its dialect's own.
    filters: TestArgs,

    /// The levels of the rules that the test case sets.
    rules: TestArgs,
}

impl TestMetadataBuilder {
    /// Create a new [TestMetadataBuilder]
    pub fn new() -> Self {
        Self {
            stage: None,
            completion: None,
            warnings: None,
            skip: false,
            args: TestArgs::new(),
            dialect: None,
            markup: Markup::default(),
            layout: Layout::default(),
            tags: TestArgs::new(),
            filters: TestArgs::new(),
            rules: TestArgs::new(),
        }
    }

    /// Add a stage value to the test.
    pub fn with_stage(&mut self, stage: StageKind) -> &mut Self {
        self.stage = Some(stage);
        self
    }

    /// Add test case arguments to the test.
    pub fn with_args(&mut self, args: TestArgs) -> &mut Self {
        self.args = args;
        self
    }

    /// Add a `completion` value to the test.
    pub fn with_completion(&mut self, completion: TestResult) -> &mut Self {
        self.completion = Some(completion);
        self
    }

    /// Specify whether the test should ignore warnings
    pub fn with_ignore_warnings(&mut self, value: HandleWarnings) -> &mut Self {
        self.warnings = Some(value);
        self
    }

    /// Specify that the test should be skipped when running.
    pub fn with_skip(&mut self, value: bool) -> &mut Self {
        self.skip = value;
        self
    }

    /// Specify the dialect to parse the test case in.
    pub fn with_dialect(&mut self, dialect: Dialect) -> &mut Self {
        self.dialect = Some(dialect);
        self
    }

    /// Specify what the test case outputs.
    pub fn with_markup(&mut self, markup: Markup) -> &mut Self {
        self.markup = markup;
        self
    }

    /// Set where the tags of the blocks go in the test case.
    pub fn with_layout(&mut self, layout: Layout) -> &mut Self {
        self.layout = layout;
        self
    }

    /// Specify the tags that the test case has besides its dialect's own.
    pub fn with_tags(&mut self, tags: TestArgs) -> &mut Self {
        self.tags = tags;
        self
    }

    /// Specify the filters that the test case has besides its dialect's own.
    pub fn with_filters(&mut self, filters: TestArgs) -> &mut Self {
        self.filters = filters;
        self
    }

    /// Specify the levels of the rules that the test case sets.
    pub fn with_rules(&mut self, rules: TestArgs) -> &mut Self {
        self.rules = rules;
        self
    }

    /// Build the [TestMetadata], defaulting to the specified defaults
    /// for any missing property.
    pub fn build(self) -> TestMetadata {
        let TestMetadata { stage, completion, warnings, .. } = TestMetadata::default();

        TestMetadata {
            completion: self.completion.unwrap_or(completion),
            stage: self.stage.unwrap_or(stage),
            warnings: self.warnings.unwrap_or(warnings),
            args: self.args,
            skip: self.skip,
            dialect: self.dialect,
            markup: self.markup,
            layout: self.layout,
            tags: self.tags,
            filters: self.filters,
            rules: self.rules,
        }
    }
}

/// The rule and the level that a test case sets it to, written as
/// `unknown-filter:error`.
pub fn rule_level(rule: &str) -> Option<(Rule, Level)> {
    let (name, level) = rule.split_once(':')?;
    Some((Rule::from_name(name)?, Level::from_name(level)?))
}

/// A [ParseWarning] is emitted by the metadata parsing function, which detects
/// invalid configurations within test cases. When the result from
/// [ParsedMetadata] is used, these warnings are later emitted using the
/// `proc_macro` diagnostic emission API.
pub enum ParseWarning {
    /// An unrecognised value for a key was provided.
    UnrecognisedValue { key: String, value: String },
    /// Some specified `key` was not recognised for the configuration
    UnrecognisedKey { key: String },
}

impl ParseWarning {
    /// Create a new [ParseWarning] for an unrecognised value.
    fn unrecognised_value(key: String, value: String) -> Self {
        Self::UnrecognisedValue { key, value }
    }

    /// Create a new [ParseWarning] for an unrecognised key.
    fn unrecognised_key(key: String) -> Self {
        Self::UnrecognisedKey { key }
    }
}

pub struct ParsedMetadata {
    pub metadata: TestMetadata,
    /// Any warning that is generated about the parsed metadata from
    /// the test case.
    pub warnings: Vec<ParseWarning>,
}

/// Function to parse the [TestMetadata] from the test file specified by the
/// path. The function will attempt to read the file at the provided
/// path, read the first line and attempt to parse test configuration
/// settings from the line which are comma separated key value pairs
/// like so:
///
/// ```ignore
/// // run=pass,stage=check
/// {% block %} ... {% endblock %}
/// ```
/// From the above example, this function will produce a [TestMetadata] that
/// specifies that this test should `pass` and should only run up until the
/// [StageKind::Check].
pub fn parse_test_case_metadata(path: &PathBuf) -> Result<ParsedMetadata, io::Error> {
    let mut source = String::new();

    // Read the first line of the file into `title`.
    let file = fs::File::open(path)?;
    let mut buffer = BufReader::new(file);
    let _ = buffer.read_line(&mut source)?;

    let mut warnings = vec![];

    // Now we begin the parsing of the line...
    if source.starts_with("//") {
        let mut builder = TestMetadataBuilder::new();

        // Turn the line into chars, start after `//`
        let mut config = peek_nth(source.chars().skip(2));

        // Continue eating `key=value` pairs until we reach the end of the input
        while config.peek().is_some() {
            // if this is a whitespace character, then we skip it
            if matches!(config.peek(), Some(' ')) {
                config.advance_by(1).unwrap();
                continue;
            }

            // Try and parse a key...
            let key = config.take_while_ref(|c| *c != '=').collect::<String>();

            // Parse the `=`
            if matches!(config.peek(), Some('=')) {
                config.advance_by(1).unwrap();
            }

            // Parse the `value` of the key
            let value =
                config.take_while_ref(|c| *c != ',').collect::<String>().trim_end().to_string();

            match key.as_str() {
                "run" => {
                    let value = match value.as_str() {
                        "fail" => TestResult::Fail,
                        "pass" => TestResult::Pass,
                        // We always default `pass` here
                        _ => {
                            warnings.push(ParseWarning::unrecognised_value(key, value));
                            TestResult::Pass
                        }
                    };

                    builder.with_completion(value);
                }
                "stage" => {
                    let stage = match value.as_str() {
                        "check" => StageKind::Check,
                        "fmt" => StageKind::Fmt,
                        _ => {
                            warnings.push(ParseWarning::unrecognised_value(key, value));
                            StageKind::default()
                        }
                    };

                    builder.with_stage(stage);
                }
                "args" => {
                    // @@Todo: we should support a simple string syntax here in order
                    // to allow for the user to provide the arguments as a string, since
                    // currently the special character like `,` will break the parsing.
                    let args = value.split(' ').map(|s| s.to_string()).collect();
                    builder.with_args(args);
                }
                "warnings" => {
                    let action = match value.as_str() {
                        "ignore" => HandleWarnings::Ignore,
                        "disallow" => HandleWarnings::Disallow,
                        "compare" => HandleWarnings::Compare,
                        _ => {
                            warnings.push(ParseWarning::unrecognised_value(key, value));
                            HandleWarnings::Compare
                        }
                    };
                    builder.with_ignore_warnings(action);
                }
                "skip" => {
                    let skip = match value.as_str() {
                        "true" => true,
                        "false" => false,
                        _ => {
                            warnings.push(ParseWarning::unrecognised_value(key, value));
                            false
                        }
                    };

                    builder.with_skip(skip);
                }
                "dialect" => match value.parse::<Dialect>() {
                    Ok(dialect) => {
                        builder.with_dialect(dialect);
                    }
                    Err(_) => warnings.push(ParseWarning::unrecognised_value(key, value)),
                },
                "markup" => match value.as_str() {
                    "html" => {
                        builder.with_markup(Markup::Html);
                    }
                    "text" => {
                        builder.with_markup(Markup::Text);
                    }
                    _ => warnings.push(ParseWarning::unrecognised_value(key, value)),
                },
                "layout" => match value.as_str() {
                    "source" => {
                        builder.with_layout(Layout::Source);
                    }
                    "blocks" => {
                        builder.with_layout(Layout::Blocks);
                    }
                    _ => warnings.push(ParseWarning::unrecognised_value(key, value)),
                },
                // The names are separated by spaces, as in `args`.
                "tags" => {
                    builder.with_tags(value.split(' ').map(|s| s.to_string()).collect());
                }
                "filters" => {
                    builder.with_filters(value.split(' ').map(|s| s.to_string()).collect());
                }
                // A level for each rule, as in `unknown-filter:error
                // foreign-comment:off`, separated by spaces.
                "rules" => {
                    let rules: TestArgs = value.split(' ').map(|s| s.to_string()).collect();
                    if rules.items.iter().any(|rule| rule_level(rule).is_none()) {
                        warnings.push(ParseWarning::unrecognised_value(key, value));
                    } else {
                        builder.with_rules(rules);
                    }
                }
                _ => {
                    warnings.push(ParseWarning::unrecognised_key(key));
                    break;
                }
            }

            // Parse an optional comma `,`
            if config.peek_nth(2).is_some() && matches!(config.peek(), Some(',')) {
                config.advance_by(1).unwrap();
            }
        }

        Ok(ParsedMetadata { warnings, metadata: builder.build() })
    } else {
        Ok(ParsedMetadata { warnings, metadata: TestMetadata::default() })
    }
}

/// Remove the configuration line from the top of a case, along with the blank
/// line that separates it from the template. The configuration line is the one
/// that [parse_test_case_metadata] reads, and isn't part of the template.
pub fn strip_config_line(contents: &str) -> &str {
    if !contents.starts_with("//") {
        return contents;
    }

    let template = contents.split_once('\n').map_or("", |(_, rest)| rest);
    template.strip_prefix("\r\n").or_else(|| template.strip_prefix('\n')).unwrap_or(template)
}

#[cfg(test)]
mod test_super {
    use super::*;

    #[test]
    fn test_strip_config_line() {
        // The line and the blank line after it are removed.
        assert_eq!(strip_config_line("// run=pass\n\n<p>a</p>\n"), "<p>a</p>\n");
        assert_eq!(strip_config_line("// run=pass\r\n\r\n<p>a</p>\r\n"), "<p>a</p>\r\n");

        // Only one blank line belongs to the configuration.
        assert_eq!(strip_config_line("// run=pass\n\n\n<p>a</p>"), "\n<p>a</p>");
        assert_eq!(strip_config_line("// run=pass\n<p>a</p>"), "<p>a</p>");
        assert_eq!(strip_config_line("// run=pass"), "");

        // Cases without a configuration line are left as they are.
        assert_eq!(strip_config_line("<p>a</p>\n"), "<p>a</p>\n");
        assert_eq!(strip_config_line(""), "");
    }
}
