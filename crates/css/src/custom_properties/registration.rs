//! Compiler-owned custom-property registrations and authored `@property` names.
//!
//! `@stillwind-property --name { ... }` declares a registration the compiler may emit.
//! Compiler metadata (`activation`, `depends-on`, `group`, `activate-on`, `value-for`)
//! is consumed here, and everything else is kept verbatim as the standard `@property`
//! body that will be emitted. The two must not be mixed, because the emitted block has
//! to be valid `@property` CSS.
//!
//! Authored `@property` rules are a separate, read-only concern:
//! [`extract_authored_property_names`] reports their names so that compiler-owned
//! registrations never shadow them, and [`extract_authored_property_syntaxes`] reports
//! their `syntax` descriptors for lint rules that check variable types.

use cssparser::{Parser, Token};
use lean_string::{LeanStr, ToLeanStr};

use stillwind_source::JoinText;

use crate::{csswg_formal_syntax, extract_named_blocks, parse_declaration_list};

/// One parsed `@stillwind-property` registration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomPropertyDefinition {
    /// Property name including the leading `--`.
    pub name: LeanStr,
    /// Standard `@property` descriptors, one per line, with the compiler metadata
    /// removed. Emitted verbatim inside the generated block.
    pub body: LeanStr,
    /// When the compiler should emit this registration.
    pub activation: CustomPropertyActivation,
    /// Custom properties this registration needs; each dependency is itself a candidate
    /// for emission.
    pub dependencies: Vec<LeanStr>,
    /// Free-form group names, used to activate registrations together.
    pub groups: Vec<LeanStr>,
    /// Ordinary property names that activate this registration when the output declares
    /// a value for them.
    pub activation_properties: Vec<LeanStr>,
    /// Ordinary properties whose value policies apply to this custom property's values.
    /// Names are decoded, lowercase, unique, and ordered as authored. An empty list
    /// leaves value policies associated with the custom property itself.
    pub value_for: Vec<LeanStr>,
}

/// One compiler-owned custom-property registration declared with
/// `@stillwind-property`. Ordinary authored `@property` rules are never added to this
/// registry and remain untouched in the output stylesheet.
///
/// The default is `Referenced`: a registration is emitted only when something reads the
/// property, which keeps unused descriptors out of the output.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CustomPropertyActivation {
    /// Emit only when required by another registration's dependency or group.
    Dependency,
    /// Emit when the property itself is declared with a value.
    Declared,
    /// Emit when the property is read through `var()`.
    #[default]
    Referenced,
    /// Emit when either condition holds.
    Either,
}

impl CustomPropertyActivation {
    /// Parses the `activation:` descriptor value; unknown values are ignored by the
    /// caller, which keeps the default in place.
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "dependency" => Some(Self::Dependency),
            "declared" => Some(Self::Declared),
            "referenced" => Some(Self::Referenced),
            "either" => Some(Self::Either),
            _ => None,
        }
    }

    /// Whether this policy is satisfied by the observed usage of one property.
    ///
    /// Both flags come from an emitted stylesheet, so activation is decided after
    /// generation rather than predicted from configuration.
    #[must_use]
    pub fn is_active(self, declared: bool, referenced: bool) -> bool {
        match self {
            Self::Dependency => false,
            Self::Declared => declared,
            Self::Referenced => referenced,
            Self::Either => declared || referenced,
        }
    }
}

/// Parses compiler-owned custom-property registrations (`@stillwind-property`) in
/// source order.
///
/// A registration inside a comment is not parsed. Blocks without a `--` name are
/// skipped rather than reported, and so are body statements that are not `name: value`
/// declarations. `value-for` accepts a comma-separated list of ordinary properties from
/// the CSSWG registry. An invalid list is ignored; the last valid list replaces earlier
/// ones.
#[must_use]
pub fn parse_property_definitions(css: &str) -> Vec<CustomPropertyDefinition> {
    extract_named_blocks(css, "@stillwind-property")
        .into_iter()
        .filter_map(|(_, header, body)| {
            let name = property_name(&header)?;
            let mut activation = CustomPropertyActivation::default();
            let mut dependencies = Vec::new();
            let mut groups = Vec::new();
            let mut activation_properties = Vec::new();
            let mut value_for = Vec::new();
            let mut standard_descriptors = Vec::new();
            for descriptor in parse_declaration_list(&body).into_iter().flatten() {
                let value = descriptor.value.as_str();
                match descriptor.name.as_str() {
                    "activation" => {
                        if let Some(parsed) = CustomPropertyActivation::parse(value) {
                            activation = parsed;
                        }
                    }
                    "depends-on" => {
                        dependencies.extend(value.split(' ').map(LeanStr::from));
                    }
                    "group" => {
                        groups.extend(value.split(' ').map(LeanStr::from));
                    }
                    "activate-on" => {
                        activation_properties.extend(value.split(' ').map(LeanStr::from));
                    }
                    "value-for" => {
                        if let Some(properties) = parse_value_properties(value) {
                            value_for = properties;
                        }
                    }
                    name => {
                        standard_descriptors.push(format_args!("{name}: {value};").to_lean_str());
                    }
                }
            }
            Some(CustomPropertyDefinition {
                name,
                body: (standard_descriptors.join_text("\n")).into(),
                activation,
                dependencies,
                groups,
                activation_properties,
                value_for,
            })
        })
        .collect()
}

/// Returns unique ordinary property names from the comma-separated descriptor value.
/// Rejects the entire list if an item is empty, unknown, or contains extra tokens.
fn parse_value_properties(value: &str) -> Option<Vec<LeanStr>> {
    let mut properties = Vec::new();
    for item in value.split(',') {
        let mut parser = Parser::new(item);
        let name = parser.expect_ident().ok()?.to_ascii_lowercase();
        parser.is_exhausted().then_some(())?;
        csswg_formal_syntax(&name)?;
        let property = name.to_lean_str();
        if !properties.contains(&property) {
            properties.push(property);
        }
    }
    Some(properties)
}

/// The descriptors of an authored `@property` rule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthoredProperty {
    /// Property name including the leading `--`.
    pub name: LeanStr,
    /// The string content of the `syntax` descriptor without quotes, such as `<length>`.
    /// `None` when the rule has no quoted `syntax`.
    pub syntax: Option<LeanStr>,
    /// The `initial-value` descriptor, or `None` when the rule has none.
    pub initial_value: Option<LeanStr>,
    /// Whether the `inherits` descriptor is `true`.
    pub inherits: bool,
}

/// Collects the authored `@property` rules in source order.
///
/// A later rule for the same name replaces an earlier one, except that the `syntax` of
/// the earlier rule remains when the later one has none.
pub fn extract_authored_properties(css: &str) -> Vec<AuthoredProperty> {
    let mut properties: Vec<AuthoredProperty> = Vec::new();
    for (_, header, body) in extract_named_blocks(css, "@property") {
        let Some(name) = property_name(&header) else {
            continue;
        };
        let earlier = properties
            .iter()
            .position(|property| property.name == name)
            .map(|index| properties.remove(index));
        let mut syntax = None;
        let mut initial_value = None;
        let mut inherits = false;
        for descriptor in parse_declaration_list(&body).into_iter().flatten() {
            let value = descriptor.value.trim();
            if descriptor.name.eq_ignore_ascii_case("syntax") {
                syntax = syntax.or_else(|| {
                    let mut parser = Parser::new(value);
                    let syntax = parser.expect_string().ok()?.trim().to_lean_str();
                    parser.is_exhausted().then_some(syntax)
                });
            } else if descriptor.name.eq_ignore_ascii_case("initial-value") {
                initial_value = Some(value.to_lean_str());
            } else if descriptor.name.eq_ignore_ascii_case("inherits") {
                inherits = value.eq_ignore_ascii_case("true");
            }
        }
        properties.push(AuthoredProperty {
            name,
            syntax: syntax.or_else(|| earlier?.syntax),
            initial_value,
            inherits,
        });
    }
    properties
}

/// Returns the authored spelling of the custom-property name that starts an at-rule
/// prelude, or `None` when the first token after whitespace and comments is not an
/// identifier that starts with `--`.
fn property_name(prelude: &str) -> Option<LeanStr> {
    let mut parser = Parser::new(prelude);
    let name = loop {
        let start = parser.position();
        match parser.next_including_whitespace_and_comments().ok()? {
            Token::WhiteSpace(_) | Token::Comment(_) => {}
            Token::Ident(_) => {
                break parser.slice_from(start);
            }
            _ => {
                return None;
            }
        }
    };
    (name.len() > 2 && name.starts_with("--")).then(|| name.to_lean_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_properties_accept_lists_and_keep_metadata_out_of_emitted_descriptors() {
        let definitions = parse_property_definitions(
            r#"@stillwind-property --size {
                syntax: "*";
                value-for: padding;
                value-for: Width, h\65 ight, width;
                value-for: height, unknown-property;
                inherits: false;
            }"#,
        );
        assert_eq!(definitions[0].value_for, ["width", "height"]);
        assert_eq!(definitions[0].body, "syntax: \"*\";\ninherits: false;");
        assert_eq!(
            parse_value_properties("scrollbar-color"),
            Some(vec!["scrollbar-color".into()])
        );
        for value in [
            "",
            "width height",
            "width,",
            ",height",
            "--size",
            "\"height\"",
            "height !important",
        ] {
            assert!(parse_value_properties(value).is_none(), "{value}");
        }
    }

    #[test]
    fn authored_properties_keep_the_last_rule_of_each_name() {
        let properties = extract_authored_properties(
            "@property --any { syntax: '*'; inherits: true; }
             @property --len { syntax: \"<length>\"; inherits: false; initial-value: 1px; }
             @property --none { inherits: true; }
             @property --any { inherits: false; }
             /* @property --comment { syntax: \"<color>\"; } */",
        );
        let property =
            |name: &str, syntax: Option<&str>, initial: Option<&str>, inherits| AuthoredProperty {
                name: name.into(),
                syntax: syntax.map(Into::into),
                initial_value: initial.map(Into::into),
                inherits,
            };
        assert_eq!(
            properties,
            [
                property("--len", Some("<length>"), Some("1px"), false),
                property("--none", None, None, true),
                property("--any", Some("*"), None, false),
            ]
        );
    }

    #[test]
    fn parses_property_activation_and_dependency_metadata() {
        let definitions = parse_property_definitions(
            r#"
                @stillwind-property --example {
                  syntax: "*";
                  inherits: false;
                  activation: referenced;
                  depends-on: --dependency-a --dependency-b;
                  group: example-group shared-group;
                  activate-on: text-shadow box-shadow;
                }
            "#,
        );

        assert_eq!(definitions.len(), 1);
        assert_eq!(
            definitions[0].activation,
            CustomPropertyActivation::Referenced
        );
        assert_eq!(
            definitions[0].dependencies,
            ["--dependency-a", "--dependency-b"]
        );
        assert_eq!(definitions[0].groups, ["example-group", "shared-group"]);
        assert_eq!(
            definitions[0].activation_properties,
            ["text-shadow", "box-shadow"]
        );
        assert!(!definitions[0].body.contains("activation"));
        assert!(!definitions[0].body.contains("depends-on"));
        assert!(!definitions[0].body.contains("group"));
        assert!(!definitions[0].body.contains("activate-on"));
    }

    #[test]
    fn registrations_ignore_comments_in_names_and_descriptors() {
        let definitions = parse_property_definitions(
            r#"@stillwind-property /* name */ --example {
                  /* group: ignored; */
                  syntax: "*"; /* activation: declared; */
                  initial-value: url("/*;");
                  depends-on: --a /* note */ --b;
                }"#,
        );
        assert_eq!(definitions.len(), 1);
        assert_eq!(definitions[0].name, "--example");
        assert_eq!(
            definitions[0].activation,
            CustomPropertyActivation::Referenced
        );
        assert_eq!(definitions[0].groups, [] as [LeanStr; 0]);
        assert_eq!(definitions[0].dependencies, ["--a", "--b"]);
        assert_eq!(
            definitions[0].body,
            "syntax: \"*\";
initial-value: url(\"/*;\");"
        );
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;

    #[test]
    fn activation_truth_table_and_authored_names_are_explicit() {
        for declared in [false, true] {
            for referenced in [false, true] {
                assert_eq!(
                    CustomPropertyActivation::Declared.is_active(declared, referenced),
                    declared
                );
                assert_eq!(
                    CustomPropertyActivation::Referenced.is_active(declared, referenced),
                    referenced
                );
                assert_eq!(
                    CustomPropertyActivation::Either.is_active(declared, referenced),
                    declared || referenced
                );
            }
        }
        assert_eq!(CustomPropertyActivation::parse("unknown"), None);
        assert_eq!(
            extract_authored_properties("@property --x {syntax:'*';} @property nope {syntax:'*';}")
                .into_iter()
                .map(|property| property.name)
                .collect::<Vec<_>>(),
            ["--x"]
        );
        assert_eq!(
            parse_property_definitions("@stillwind-property nope {syntax:'*';}"),
            [] as [CustomPropertyDefinition; 0]
        );
    }
}
