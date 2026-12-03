//! Gives the parts of a split document their own cascade sublayers.
//!
//! A host that loads each part as a separate stylesheet links the parts in an order
//! that it chooses, such as the chunk loading order of a framework. Rules directly in
//! one cascade layer win by specificity and then by source order, so a different link
//! order changes which declarations win. [`layer_fragments`] moves every rule of the
//! layer that encloses the utilities slot into sublayers of that layer and adds one
//! statement that declares their order. The cascade then follows the statement and
//! not the link order.
//!
//! Layer order takes precedence over specificity, so one sublayer for each part would
//! let a later part win over a more specific rule of an earlier part. The layer
//! therefore has one bucket for each importance and specificity of its declarations,
//! and each bucket has one sublayer for each part that has declarations of that kind.
//! Normal buckets are declared from the lowest to the highest specificity, and the
//! parts in each of them in part order. Important declarations reverse the precedence
//! of layers but not of specificity, so important buckets are declared from the highest
//! to the lowest specificity, and the parts in each of them in reverse. The cascade
//! then compares specificity first and part order second, as it compares specificity
//! and source order in one stylesheet.
//!
//! Non-goals: rules outside that layer keep their position only, and rules that other
//! stylesheets write directly in the same layer win over every part, because they form
//! the implicit last sublayer. `@scope` proximity is compared after layer order, so two
//! parts whose scoped rules have equal specificity follow part order instead of
//! proximity.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use cssparser::{Parser, Token};
use lean_string::{LeanString, ToLeanString};

use stillwind_css::{CascadeKey, CssOutputNode, CssOutputTemplate, split_cascade, wrap_rule};
use stillwind_diagnostics::CompileDiagnostic;
use stillwind_source::{Fingerprint, ModuleId};

/// One fragment of a document plan, before a host packs fragments into parts.
pub(crate) struct PlannedFragment {
    /// CSS of the fragment with its complete enclosing context.
    pub css: LeanString,
    /// Byte range of the rule in the reference stylesheet. The statement that
    /// [`layer_fragments`] inserts has an empty range at the position of the fragment
    /// that follows it.
    pub range: Range<usize>,
    /// Headers of the enclosing groups, outermost first.
    pub wrappers: Vec<LeanString>,
    /// Text of the rule without its wrappers.
    pub rule: LeanString,
    /// Template node ordinal of the fragment.
    pub slot: usize,
    /// Producers whose source ranges contribute to the fragment. Empty means shared
    /// support.
    pub owners: BTreeSet<ModuleId>,
    /// Whether [`layer_fragments`] moved the rule into a part sublayer. Hosts may link
    /// such a fragment at any position after the statement that orders the sublayers.
    pub layered: bool,
}

/// Moves the rules of the utilities layer into sublayers for each part and cascade
/// bucket and inserts the statement that orders them.
///
/// `fragments` must be the fragments of a document render of `template`, in reference
/// order. A part is a maximal run of adjacent fragments with equal owners, as a host
/// packs them. The sublayer names come from the content of the part and from the
/// number of earlier parts with the same content, so the CSS of a part changes only
/// when the part changes. A part has a sublayer only in the buckets of its own
/// declarations. The statement precedes the first rule of the
/// layer and has no owners, so every selection that loads a part also loads the
/// statement before it. Without a utilities slot, or without rules of the slot, the
/// fragments stay unchanged.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::SplitUtilitiesLayer`] when a utilities slot is not
/// inside a named layer, when the layer is inside a group that the stylesheet keeps
/// whole, or when utilities slots are inside different layers. Returns
/// [`CompileDiagnostic::SplitNestedLayer`] when the stylesheet declares a layer inside
/// the utilities layer, and [`CompileDiagnostic::InvalidGeneratedCss`] when a rule
/// cannot be parsed. The fragments may be partly changed on error.
pub(crate) fn layer_fragments(
    fragments: &mut Vec<PlannedFragment>,
    template: &CssOutputTemplate,
) -> Result<(), CompileDiagnostic> {
    let Some(path) = utilities_layer(fragments, template)? else {
        return Ok(());
    };
    let dotted = path.join(".").to_lean_string();
    let mut inside = Vec::with_capacity(fragments.len());
    for fragment in fragments.iter() {
        let own = layer_path(&fragment.wrappers);
        let declares = layer_name(&fragment.rule).is_some_and(|names| !names.is_empty());
        if own.starts_with(&path) && (own.len() > path.len() || declares) {
            return Err(CompileDiagnostic::SplitNestedLayer {
                layer: dotted.clone().into(),
            });
        }
        inside.push(own == path);
    }
    let Some(first) = inside.iter().position(|inside| *inside) else {
        return Ok(());
    };
    let at = fragments[first].range.start;
    let slot = fragments[first].slot;
    fragments.insert(
        first,
        PlannedFragment {
            css: LeanString::new(),
            range: at..at,
            wrappers: Vec::new(),
            rule: LeanString::new(),
            slot,
            owners: BTreeSet::new(),
            layered: false,
        },
    );
    inside.insert(first, false);

    // Runs of adjacent fragments with equal owners, as hosts pack them into parts.
    let mut runs: Vec<Range<usize>> = Vec::new();
    for index in 0..fragments.len() {
        match runs.last_mut() {
            Some(run) if fragments[run.start].owners == fragments[index].owners => {
                run.end = index + 1;
            }
            _ => runs.push(index..index + 1),
        }
    }
    let mut used = BTreeSet::new();
    let mut occurrences: BTreeMap<LeanString, usize> = BTreeMap::new();
    let mut buckets: BTreeMap<CascadeKey, Vec<LeanString>> = BTreeMap::new();
    for run in runs {
        if !inside[run.clone()].iter().any(|inside| *inside) {
            continue;
        }
        let content = without_resources(
            &run.clone()
                .filter(|index| *index != first)
                .map(|index| fragments[index].css.as_str())
                .collect::<LeanString>(),
        );
        let occurrence = occurrences.entry(content.clone()).or_insert(0);
        let hash = Fingerprint::of(format!("{occurrence}\0{content}")).0;
        *occurrence += 1;
        let name = (6..=hash.len())
            .map(|length| &hash[..length])
            .find(|name| !used.contains(*name))
            .unwrap_or(&hash[..])
            .to_lean_string();
        used.insert(name.clone());
        let part = format_args!("s{name}").to_lean_string();
        let mut keys = BTreeSet::new();
        for index in run.filter(|index| inside[*index]) {
            keys.extend(layer_fragment(&mut fragments[index], path.len(), &part)?);
            fragments[index].layered = true;
        }
        for key in keys {
            buckets.entry(key).or_default().push(part.clone());
        }
    }
    let (normal, important): (Vec<_>, Vec<_>) =
        buckets.into_iter().partition(|(key, _)| !key.important);
    let ordered = normal
        .into_iter()
        .chain(important.into_iter().rev().map(|(key, mut parts)| {
            parts.reverse();
            (key, parts)
        }));
    let mut names = Vec::new();
    let mut blocks = LeanString::new();
    for (key, parts) in ordered {
        let bucket = bucket_name(key);
        blocks.push_str(&format!("@layer {bucket}{{@layer {};}}", parts.join(",")));
        names.push(bucket);
    }
    fragments[first].css =
        format_args!("@layer {dotted}{{@layer {};{blocks}}}", names.join(",")).to_lean_string();
    Ok(())
}

/// Returns the name of the bucket for declarations with `key`, such as `n0-1-0` for
/// normal declarations of one class or `i0-2-0` for important declarations of two.
fn bucket_name(key: CascadeKey) -> LeanString {
    let specificity = key.specificity;
    format_args!(
        "{}{}-{}-{}",
        if key.important { 'i' } else { 'n' },
        specificity.ids,
        specificity.classes,
        specificity.types
    )
    .to_lean_string()
}

/// Returns `css` with each resource placeholder replaced by the same text.
///
/// A placeholder hashes the path of the stylesheet that names the resource, so it
/// differs between checkouts of one project. Layer names must not differ with it.
fn without_resources(css: &str) -> LeanString {
    const PREFIX: &str = "__stillwind_resource_";
    let mut output = LeanString::new();
    let mut rest = css;
    while let Some(start) = rest.find(PREFIX) {
        output.push_str(&rest[..start]);
        output.push_str(PREFIX);
        let tail = &rest[start + PREFIX.len()..];
        rest = tail.find("__").map_or(tail, |end| &tail[end..]);
    }
    output.push_str(rest);
    output
}

/// Returns the path of the layer that encloses the utilities slots, or `None` when no
/// fragment comes from a utilities slot.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::SplitUtilitiesLayer`] when a utilities slot is not
/// inside a named layer of the fragments, or when the slots are inside different
/// layers.
fn utilities_layer(
    fragments: &[PlannedFragment],
    template: &CssOutputTemplate,
) -> Result<Option<Vec<LeanString>>, CompileDiagnostic> {
    let slots = utilities_slots(template);
    if slots.values().any(Option::is_none) {
        return Err(CompileDiagnostic::SplitUtilitiesLayer);
    }
    let mut paths = BTreeSet::new();
    for fragment in fragments {
        if let Some(Some(layer)) = slots.get(&fragment.slot) {
            let path = fragment
                .wrappers
                .get(..=*layer)
                .filter(|wrappers| {
                    wrappers
                        .last()
                        .is_some_and(|last| layer_name(last).is_some())
                })
                .map(layer_path)
                .ok_or(CompileDiagnostic::SplitUtilitiesLayer)?;
            paths.insert(path);
        }
    }
    let path = paths.pop_first();
    if !paths.is_empty() || path.as_ref().is_some_and(Vec::is_empty) {
        return Err(CompileDiagnostic::SplitUtilitiesLayer);
    }
    Ok(path)
}

/// Moves the declarations of `fragment` into the sublayer `part` of the bucket for
/// their importance and specificity, directly inside the wrappers that open the first
/// `length` names of its layer path. Returns the keys of the buckets that the fragment
/// uses.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::InvalidGeneratedCss`] when the rule cannot be parsed.
fn layer_fragment(
    fragment: &mut PlannedFragment,
    length: usize,
    part: &LeanString,
) -> Result<Vec<CascadeKey>, CompileDiagnostic> {
    let depth = layer_depth(&fragment.wrappers, length);
    let (outer, inner) = fragment.wrappers.split_at(depth);
    let copies = split_cascade(&fragment.rule)
        .map_err(|offset| CompileDiagnostic::InvalidGeneratedCss { offset })?;
    let mut body = LeanString::new();
    for copy in &copies {
        let bucket = bucket_name(copy.key);
        body.push_str(&wrap_rule(
            &[format_args!("@layer {bucket}.{part}").to_lean_string()],
            &wrap_rule(inner, &copy.css),
        ));
    }
    fragment.css = wrap_rule(outer, &body);
    Ok(copies.into_iter().map(|copy| copy.key).collect())
}

/// Returns the ordinal of each utilities slot in `template`, with the index of its
/// innermost enclosing `@layer` group among its enclosing groups, or `None` when no
/// layer encloses the slot.
///
/// Ordinals count every node in depth-first order, as the template emitter numbers
/// them for fragment slots.
fn utilities_slots(template: &CssOutputTemplate) -> BTreeMap<usize, Option<usize>> {
    fn visit(
        nodes: &[CssOutputNode],
        groups: &mut Vec<bool>,
        position: &mut usize,
        slots: &mut BTreeMap<usize, Option<usize>>,
    ) {
        for node in nodes {
            let ordinal = *position;
            *position += 1;
            match node {
                CssOutputNode::Group {
                    header, children, ..
                } => {
                    groups.push(layer_name(header).is_some());
                    visit(children, groups, position, slots);
                    groups.pop();
                }
                CssOutputNode::Style { children, .. } => {
                    visit(children, groups, position, slots);
                }
                CssOutputNode::Utilities => {
                    slots.insert(ordinal, groups.iter().rposition(|layer| *layer));
                }
                _ => {}
            }
        }
    }
    let mut slots = BTreeMap::new();
    visit(&template.nodes, &mut Vec::new(), &mut 0, &mut slots);
    slots
}

/// Returns the names of the layer that `header` names, split at dots, or `None` when
/// `header` does not start with `@layer`. An anonymous layer returns an empty list. A
/// statement that lists several layers returns the names of the first one.
fn layer_name(header: &str) -> Option<Vec<LeanString>> {
    let mut parser = Parser::new(header);
    if !matches!(parser.next(), Ok(Token::AtKeyword(name)) if name.eq_ignore_ascii_case("layer")) {
        return None;
    }
    let mut names = Vec::new();
    while let Ok(token) = parser.next() {
        match token {
            Token::Ident(name) => names.push(name.to_lean_string()),
            Token::Delim('.') => {}
            _ => break,
        }
    }
    Some(names)
}

/// Returns the dotted path of the layers that `wrappers` open, outermost first.
fn layer_path(wrappers: &[LeanString]) -> Vec<LeanString> {
    wrappers
        .iter()
        .filter_map(|wrapper| layer_name(wrapper))
        .flatten()
        .collect()
}

/// Returns the number of leading `wrappers` that open the first `length` names of the
/// layer path. The caller must know that the wrappers open at least `length` names.
fn layer_depth(wrappers: &[LeanString], length: usize) -> usize {
    let mut names = 0;
    for (index, wrapper) in wrappers.iter().enumerate() {
        names += layer_name(wrapper).map_or(0, |layer| layer.len());
        if names >= length {
            return index + 1;
        }
    }
    wrappers.len()
}

#[cfg(test)]
mod tests {
    use stillwind_css::stylesheet_fragments;

    use super::*;

    /// Returns a template with `nodes` and planned fragments of `css`, owned by the
    /// producer of each rule that names `.p<producer>`.
    fn plan(css: &str, slot: usize) -> Vec<PlannedFragment> {
        stylesheet_fragments(css)
            .unwrap()
            .into_iter()
            .map(|fragment| {
                let rule: LeanString = css[fragment.range.clone()].into();
                let owners = rule
                    .split(".p")
                    .skip(1)
                    .filter_map(|rest| rest.chars().next())
                    .map(|producer| ModuleId::from(producer.to_string().as_str()))
                    .collect();
                let utilities = fragment
                    .wrappers
                    .iter()
                    .any(|wrapper| wrapper == "@layer u");
                PlannedFragment {
                    css: fragment.css,
                    range: fragment.range,
                    wrappers: fragment.wrappers,
                    rule,
                    slot: if utilities { slot } else { 0 },
                    owners,
                    layered: false,
                }
            })
            .collect()
    }

    fn template(nodes: Vec<CssOutputNode>) -> CssOutputTemplate {
        CssOutputTemplate {
            nodes,
            ..CssOutputTemplate::default()
        }
    }

    fn group(header: &str, children: Vec<CssOutputNode>) -> CssOutputNode {
        CssOutputNode::Group {
            header: header.into(),
            children,
            origin: None,
        }
    }

    /// Returns the part sublayer of the first rule in the fragment `css`.
    fn part_of(css: &str) -> &str {
        let rest = &css[css.find('.').unwrap() + 1..];
        &rest[..rest.find('{').unwrap()]
    }

    #[test]
    fn buckets_order_specificity_before_parts_and_reverse_important_declarations() {
        let template = template(vec![group("@layer u", vec![CssOutputNode::Utilities])]);
        let mut fragments = plan(
            "@layer base{.a{color:red}}@layer u{.p1:hover{color:red}.p2{color:blue!important;width:0}.p3:hover{margin:0!important}.p4{color:green!important}}",
            1,
        );
        layer_fragments(&mut fragments, &template).unwrap();
        let css: Vec<_> = fragments
            .iter()
            .map(|fragment| fragment.css.as_str())
            .collect();
        assert_eq!(css[0], "@layer base{.a{color:red}}");
        let [a, b, c, d] = [2, 3, 4, 5].map(|index| part_of(css[index]));
        assert_eq!(
            css[3],
            format!(
                "@layer u{{@layer n0-1-0.{b}{{.p2{{width:0}}}}@layer i0-1-0.{b}{{.p2{{color:blue!important;}}}}}}"
            )
        );
        assert_eq!(
            css[1],
            format!(
                "@layer u{{@layer n0-1-0,n0-2-0,i0-2-0,i0-1-0;@layer n0-1-0{{@layer {b};}}@layer n0-2-0{{@layer {a};}}@layer i0-2-0{{@layer {c};}}@layer i0-1-0{{@layer {d},{b};}}}}"
            )
        );
        let at = fragments[2].range.start;
        assert!(fragments[1].owners.is_empty() && fragments[1].range == (at..at));
        assert_eq!(
            fragments
                .iter()
                .map(|fragment| fragment.layered)
                .collect::<Vec<_>>(),
            [false, false, true, true, true, true]
        );
    }

    #[test]
    fn layer_names_follow_part_content_and_repeated_occurrences() {
        let template = template(vec![group("@layer u", vec![CssOutputNode::Utilities])]);
        let names = |css: &str| {
            let mut fragments = plan(css, 1);
            layer_fragments(&mut fragments, &template).unwrap();
            fragments[1..]
                .iter()
                .map(|fragment| part_of(&fragment.css).to_owned())
                .collect::<Vec<_>>()
        };
        let one = names("@layer u{.p1{color:red}.p2{color:blue}}");
        let two = names("@layer u{.p3{color:green}.p1{color:red}.p2{color:blue}}");
        assert_eq!(one, two[1..]);
        let repeated = names("@layer u{.p1{color:red}.p2{color:blue}.p1{color:red}}");
        assert_eq!(repeated[0].len(), repeated[2].len());
        assert_ne!(repeated[0], repeated[2]);
    }

    #[test]
    fn layer_names_ignore_the_paths_in_resource_placeholders() {
        let template = template(vec![group("@layer u", vec![CssOutputNode::Utilities])]);
        let statement = |placeholder: &str| {
            let mut fragments = plan(
                &format!(
                    "@layer u{{.p1{{background:url(\"__stillwind_resource_{placeholder}__\")}}}}"
                ),
                1,
            );
            layer_fragments(&mut fragments, &template).unwrap();
            fragments[0].css.clone()
        };
        assert_eq!(statement("aaaa"), statement("bbbb"));
    }

    #[test]
    fn split_layers_require_one_named_layer_without_nested_layers() {
        let unlayered = template(vec![CssOutputNode::Utilities]);
        let mut fragments = plan(".p1{color:red}", 0);
        assert!(matches!(
            layer_fragments(&mut fragments, &unlayered),
            Err(CompileDiagnostic::SplitUtilitiesLayer)
        ));
        let layered = template(vec![group("@layer u", vec![CssOutputNode::Utilities])]);
        let mut fragments = plan("@layer u{.p1{color:red}@layer x{.a{color:blue}}}", 1);
        assert!(matches!(
            layer_fragments(&mut fragments, &layered),
            Err(CompileDiagnostic::SplitNestedLayer { layer }) if layer.as_str() == "u"
        ));
    }
}
