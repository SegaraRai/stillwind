//! Fatal diagnostic payloads and message templates.

use lean_string::LeanStr;
use serde::{Deserialize, Serialize};

use stillwind_source::{BytePos, CssSourceName, FileId, Position, Span, Utf16Offset};

use super::SourceFailureContext;

/// Typed causes and display templates for fatal compilation errors.
///
/// Each variant has a unique reporting code. The diagnostic owns cause data and its
/// message template; [`super::CompileError`] supplies the reporting location, optional
/// source name, and notes. Match variants to inspect causes. Variants are declared in
/// the order of their reporting codes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum CompileDiagnostic {
    /// The host-selected framework differs from the original component format.
    #[error(
        "explicit framework `{framework}` conflicts with the {source_format} source format, which requires `{required}`"
    )]
    FrameworkConstraintConflict {
        /// Lowercase framework name supplied by the host.
        framework: LeanStr,
        /// Display label of the source component format.
        source_format: LeanStr,
        /// Lowercase framework name that the source component format requires.
        required: LeanStr,
    },
    /// A configured custom-property prefix fails the required shape or minimum length.
    #[error("{option} must start with `--` and end with `-`, got `{value}`")]
    InvalidPropertyPrefix {
        /// Configuration field name: `prefix`, `tailwindPrefix`, or `themePrefix`.
        option: LeanStr,
        /// Rejected prefix supplied by the host.
        value: LeanStr,
    },
    /// A configured generated-name hash length cannot spell one request digest.
    #[error("hashLength must be between 1 and {maximum} base-36 digits, not {length}")]
    InvalidHashLength {
        /// Rejected length supplied by the host or configuration.
        length: usize,
        /// Longest base-36 spelling of one request digest.
        maximum: usize,
    },
    /// Two generated symbols would publish the same identifier.
    #[error(
        "generated identifier collision: `{name}`; increase `hashLength` or check custom name generation"
    )]
    GeneratedIdentifierCollision {
        /// Identifier whose generated definitions collide.
        name: Box<str>,
    },
    /// A lint policy cannot be evaluated with the supplied options.
    #[error("invalid `{rule}` lint configuration: {detail}")]
    InvalidLintConfiguration {
        /// Stable lint rule name.
        rule: LeanStr,
        /// Invalid field or missing required policy.
        detail: LeanStr,
    },
    /// The JavaScript parser rejected the input; external details belong in wrapper
    /// notes.
    #[error("JavaScript parse error")]
    JavaScriptParse,
    /// A component parser rejected the original source.
    #[error("invalid component syntax: {detail}")]
    ComponentSyntax {
        /// Explanation supplied by the component parser.
        detail: LeanStr,
    },
    /// A string contains invalid Unicode.
    #[error("string contains invalid Unicode")]
    InvalidUnicodeString,
    /// A macro use was not consumed at a supported style input position.
    #[error(
        "{syntax} must be used as an input to style(); it cannot be used as a standalone runtime value"
    )]
    UnconsumedMacroUse {
        /// Display spelling of the rejected projection, variant, or keyframes use.
        syntax: LeanStr,
    },
    /// A macro read remains after lowering, preventing removal of its binding.
    #[error("macro binding `{local}` has a reference that could not be transformed")]
    UntransformedMacroReference {
        /// Local name of the macro binding.
        local: LeanStr,
        /// Range of the macro read left intact by lowering.
        span: Span,
    },
    /// `style.forward()` is called through an entrypoint whose framework has no
    /// component props to forward.
    #[error("style.forward() is not available from `{entrypoint}`")]
    UnavailableStyleForward {
        /// Module specifier of the macro entrypoint, such as `stillwind/lit`.
        entrypoint: LeanStr,
    },
    /// Style producers form a cycle within the composition graph.
    #[error("style composition contains a circular dependency")]
    CompositionCycle,
    /// A composition dependency has no available producer artifact.
    #[error("composed style base is unavailable")]
    UnavailableStyleBase,
    /// An assignment changed the declaration identities carried by a value.
    #[error("reassignment changes the Stillwind declaration identity: {detail}")]
    IdentityAssignment {
        /// Checker explanation for the assignment.
        detail: LeanStr,
    },
    /// A value no longer identifies a finite set of Stillwind declarations.
    #[error("cannot statically determine Stillwind declaration identity: {detail}")]
    IdentityUnavailable {
        /// Checker explanation for the value.
        detail: LeanStr,
    },
    /// The retained authored CSS failed stylesheet parsing.
    #[error("CSS parse error: {detail}")]
    CssParse {
        /// Display text from the authored stylesheet parser.
        detail: LeanStr,
    },
    /// A CSS block has no closing delimiter.
    #[error("unterminated CSS block")]
    UnterminatedCssBlock {
        /// Zero-based UTF-8 byte offset in the buffer parsed by the failing operation.
        offset: usize,
    },
    /// A CSS block cannot be consumed as one balanced block.
    #[error("invalid CSS block")]
    InvalidCssBlock {
        /// Zero-based UTF-8 byte offset in the buffer parsed by the failing operation.
        offset: usize,
    },
    /// A CSS construct nests deeper than the depth the scanner can process.
    #[error("CSS nesting exceeds {limit} levels")]
    CssNestingTooDeep {
        /// Zero-based UTF-8 byte offset in the buffer parsed by the failing operation.
        offset: usize,
        /// Deepest nesting level the failing operation accepts.
        limit: usize,
    },
    /// The output template has no destination for generated utility rules.
    #[error("generated utilities require `@stillwind-slot utilities;` in the CSS entry graph")]
    MissingUtilitiesSlot,
    /// The output template lacks a destination for generated support CSS.
    #[error("generated support requires `@stillwind-slot {slot};` in the CSS entry graph")]
    MissingSupportSlot {
        /// Slot name without the `@stillwind-slot` directive or trailing semicolon.
        slot: LeanStr,
    },
    /// An authored requirement directive contains malformed names or syntax.
    #[error("invalid Stillwind property requirement")]
    MalformedPropertyRequirement {
        /// Byte offset of the directive within its CSS body.
        offset: usize,
    },
    /// A matched utility definition contains a malformed requirement directive.
    #[error("utility `{utility}` has an invalid property requirement")]
    MalformedUtilityRequirement {
        /// Registered utility name.
        utility: LeanStr,
        /// Byte offset within the definition body.
        offset: usize,
    },
    /// A prefixed theme variable would replace a registered internal custom property.
    #[error("theme variable `{token}` becomes `{property}`, which Stillwind uses internally")]
    ThemePrefixCollision {
        /// Authored theme variable name, including the leading `--`.
        token: LeanStr,
        /// Output name that the variable and the registered property share.
        property: LeanStr,
    },
    /// An authored requirement names a custom property that nothing registers.
    #[error("required custom property `{name}` has no `@stillwind-property` registration")]
    UnknownRequiredProperty {
        /// Custom property name, including the leading `--`.
        name: LeanStr,
    },
    /// CSS parsing failed while collecting custom-property usage.
    #[error("cannot parse CSS while collecting custom-property usage: {detail}")]
    PropertyUsageParse {
        /// Display text from the CSS parser used to collect custom-property usage.
        detail: LeanStr,
    },
    /// A `--theme()` call has invalid syntax at a byte offset within its value.
    #[error("invalid `--theme()` reference: {detail}")]
    InvalidThemeReference {
        /// Zero-based UTF-8 byte offset within the containing value.
        offset: usize,
        /// Syntax error reported by the theme resolver.
        detail: LeanStr,
    },
    /// An application depends on itself through one or more utility definitions.
    #[error("circular @apply dependency for utility `{utility}`")]
    CircularUtilityApplication {
        /// Candidate repeated in the active application dependency path.
        utility: LeanStr,
    },
    /// Split emission cannot give the parts their own cascade sublayers, because a
    /// utilities slot is not inside a named cascade layer that the stylesheet can split,
    /// or because repeated utilities slots are inside different layers.
    #[error(
        "split emission requires every `@stillwind-slot utilities;` inside one named cascade layer"
    )]
    SplitUtilitiesLayer,
    /// Split emission cannot keep the order of a cascade layer that the stylesheet
    /// declares inside the layer of the utilities slot.
    #[error("split emission cannot order cascade layers nested in the utilities layer `{layer}`")]
    SplitNestedLayer {
        /// Dotted name of the layer that contains the utilities slot.
        layer: LeanStr,
    },
    /// A value cannot be resolved locally without host checker facts.
    #[error("{subject} require TypeScript checker facts")]
    CheckerFactsRequired {
        /// Kind of value whose resolution needs checker facts.
        subject: CheckerFactsSubject,
    },
    /// Checker facts fail schema, revision, range, or payload validation.
    #[error("incompatible, stale or invalid TypeScript facts")]
    InvalidTypeScriptFacts,
    /// Checker facts assign a symbolic value to an incompatible asset kind.
    #[error("invalid symbolic kinds in TypeScript facts")]
    InvalidSymbolicFacts,
    /// A required original expression has no usable checker target.
    #[error("cannot locate the checker expression: {detail}")]
    CheckerTargetUnavailable {
        /// Operation whose checker target is missing.
        detail: LeanStr,
    },
    /// A framework projection map failed structural validation.
    #[error("invalid projection map: {detail}")]
    ProjectionMap {
        /// Structural validation explanation from the projection map.
        detail: LeanStr,
    },
    /// A generated span has no unique corresponding source range.
    #[error("cannot verify the original expression or declaration after component conversion")]
    ProjectionUnmapped {
        /// Generated-source range for which no unique original range exists.
        span: Span,
    },
    /// Mapped generated text differs from its original source text.
    #[error("generated expression or declaration does not match the original source")]
    ProjectionContent {
        /// Range involved in the failed generated-to-original text correspondence
        /// check.
        span: Span,
    },
    /// A converter produced code that the configured parser cannot read.
    #[error("cannot parse the code generated by the component converter: {detail}")]
    ProjectionSyntax {
        /// Parser explanation for the generated buffer.
        detail: LeanStr,
    },
    /// A converter or checker projection could not produce the required correspondence.
    #[error("cannot prepare the component projection: {detail}")]
    ProjectionPreparation {
        /// Explanation supplied by the projection adapter.
        detail: LeanStr,
    },
    /// A UTF-16 code-unit offset cannot be converted to a source position.
    #[error("invalid UTF-16 offset {}", offset.0)]
    InvalidUtf16Offset {
        /// Rejected zero-based UTF-16 code-unit offset.
        offset: Utf16Offset,
    },
    /// A line and UTF-16 column cannot be converted to a source offset.
    #[error("invalid UTF-16 position {}:{}", position.line + 1, position.utf16_column + 1)]
    InvalidUtf16Position {
        /// Rejected zero-based line and UTF-16 column.
        position: Position,
    },
    /// A UTF-8 byte offset cannot be converted to a source position.
    #[error("invalid UTF-8 byte offset {}", offset.0)]
    InvalidUtf8Offset {
        /// Zero-based UTF-8 byte offset in the buffer parsed by the failing operation.
        offset: BytePos,
    },
    /// A macro binding has reads without verified projection correspondence.
    #[error("cannot verify every reference to macro `{local}` after component conversion")]
    UnmappedMacroReference {
        /// Local name of the macro binding.
        local: LeanStr,
        /// Macro binding range whose references lack verified source correspondence.
        span: Span,
    },
    /// No host-supplied editable region of a projected source contains a required edit.
    #[error("no editable projection region contains the required edit")]
    EditOutsideEditableRegion {
        /// Original range of the runtime use or replacement outside every editable
        /// region.
        span: Span,
    },
    /// A quoted editable region is not delimited by the quote that the host recorded.
    #[error("projected attribute is not delimited by its recorded quote")]
    AttributeQuoteMismatch {
        /// Original range of the editable region.
        span: Span,
    },
    /// Single-buffer loading encountered imports requiring host resolution.
    #[error("host must resolve CSS imports using DesignSystemLoader: {requests}")]
    UnresolvedCssImports {
        /// Debug representation of the ordered host file requests.
        requests: LeanStr,
    },
    /// The first loader response does not contain exactly one root source.
    #[error("initial provide must contain exactly one file (conventionally ID 0), got {count}")]
    InvalidCssInitialBatch {
        /// Number of supplied root sources.
        count: usize,
    },
    /// A response does not correspond to one outstanding loader request.
    #[error("unknown or duplicate request ID {id}")]
    UnknownCssRequest {
        /// Request identifier that was unknown or already answered.
        id: u32,
    },
    /// One host source name was supplied with differing document identity or contents.
    #[error("conflicting CSS source for {name}")]
    ConflictingCssSource {
        /// Opaque source name supplied by the host.
        name: CssSourceName,
    },
    /// A file response was supplied after the loader reached a terminal state.
    #[error("provide called after completion")]
    CssLoadAlreadyComplete,
    /// The host answered the root CSS request as unresolved.
    #[error("the root CSS source cannot be answered as unresolved")]
    UnresolvedCssRoot,
    /// The loader cannot allocate another request identifier.
    #[error("CSS request IDs exhausted")]
    CssRequestIdExhausted,
    /// The loader cannot allocate another source-file identifier.
    #[error("too many CSS sources")]
    CssSourceIdExhausted,
    /// An internal buffer was given a source-map entry for an original document.
    #[error("an internal source cannot have a source-map entry")]
    SourceInternalMap {
        /// Operation that attempted to register the buffer.
        context: SourceFailureContext,
    },
    /// A source operation exceeds the supported 32-bit coordinate space.
    #[error("source size or offset {value} exceeds the 32-bit source limit")]
    SourceTooLarge {
        /// Requested source length or offset outside the supported coordinate space.
        value: usize,
        /// Operation that encountered this source failure.
        context: SourceFailureContext,
    },
    /// A source operation requested an unusable byte range.
    #[error("invalid source byte range {start}..{end}")]
    SourceInvalidRange {
        /// Inclusive byte offset of the rejected range.
        start: usize,
        /// Exclusive byte offset of the rejected range.
        end: usize,
        /// Operation that encountered this source failure.
        context: SourceFailureContext,
    },
    /// A span was applied to a different source file.
    #[error("span belongs to file #{}, expected file #{}", actual.0, expected.0)]
    SourceWrongFile {
        /// File identity required by the source buffer.
        expected: FileId,
        /// File identity carried by the rejected span.
        actual: FileId,
        /// Operation that encountered this source failure.
        context: SourceFailureContext,
    },
    /// A source operation rejected a span's bounds or UTF-8 boundaries.
    #[error("invalid source span {}..{} in file #{}", span.start.0, span.end.0, span.file.0)]
    SourceInvalidSpan {
        /// Rejected span, including its source identity and half-open UTF-8 byte range.
        span: Span,
        /// Operation that encountered this source failure.
        context: SourceFailureContext,
    },
    /// A source operation rejected a UTF-8 byte position.
    #[error("invalid byte offset {}", offset.0)]
    SourceInvalidOffset {
        /// Zero-based UTF-8 byte offset in the buffer parsed by the failing operation.
        offset: BytePos,
        /// Operation that encountered this source failure.
        context: SourceFailureContext,
    },
    /// A parsed CSS position cannot be represented by source coordinates.
    #[error("CSS source offset {offset} exceeds the 32-bit source limit")]
    CssOffsetTooLarge {
        /// Zero-based UTF-8 byte offset in the buffer parsed by the failing operation.
        offset: usize,
    },
    /// Rendered source exceeds the supported coordinate range.
    #[error("rendered source exceeds the 32-bit coordinate limit")]
    RenderedSourceTooLarge,
    /// A module needs a macro import to anchor runtime or stylesheet imports, but its
    /// import realm has none.
    #[error("no verified macro import anchor for runtime use")]
    MissingRuntimeAnchor {
        /// Runtime-use range whose import realm lacks a verified macro anchor.
        span: Span,
    },
    /// An explicit CSS import lacks the host-provided virtual module target.
    #[error("explicit module CSS import requires a host-allocated virtual module")]
    MissingModuleCssTarget {
        /// Explicit module-CSS import range that requires a host-provided target.
        span: Span,
    },
    /// A host-provided identifier generator failed for one name.
    #[error("identifier generation failed for {family}: {detail}")]
    IdentifierGenerationFailed {
        /// Identifier family the generator was asked for.
        family: Box<str>,
        /// Generator-supplied failure description, not interpreted by the compiler.
        detail: Box<str>,
    },
    /// A failed compilation was passed to source-transform rendering.
    #[error("source replacement was requested for a failed compilation")]
    TransformAfterFailedCompilation,
    /// Generated CSS cannot be split into complete rule blocks.
    #[error("invalid generated CSS block")]
    InvalidGeneratedCss {
        /// Zero-based UTF-8 byte offset within the offending generated CSS
        /// contribution.
        offset: usize,
    },
    /// A stylesheet contribution refers to a rule absent from the retained artifact.
    #[error("stylesheet contribution references a missing rule")]
    MissingRule,
    /// The loader's source graph is inconsistent with its tracked dependencies.
    #[error("inconsistent CSS source graph")]
    InvalidCssGraph,
    /// Macro import spans or realm metadata produced by the frontend are inconsistent
    /// with the source.
    #[error("invalid macro import metadata")]
    InvalidMacroImportMetadata {
        /// Import declaration or runtime-use range associated with inconsistent
        /// metadata.
        span: Span,
    },
    /// A selected macro import anchor has no removal edit to receive runtime imports.
    #[error("macro import has no removal edit for runtime imports")]
    MissingAnchorEdit {
        /// Import declaration selected as the anchor.
        span: Span,
    },
    /// A generated source transform contains invalid expression mapping metadata.
    #[error("invalid expression mapping in source replacement")]
    InvalidTransformExpressionMapping {
        /// Original call span carrying the replacement.
        span: Span,
    },
    /// The compiler applied source coordinates that it produced, and the source
    /// rejected them. Source failures of host-supplied coordinates use the `Source*`
    /// variants.
    #[error("invalid source coordinates during {context}: {detail}")]
    InvalidInternalSourceCoordinates {
        /// Operation that applied the coordinates.
        context: SourceFailureContext,
        /// Message of the source failure.
        detail: LeanStr,
    },
    /// Generated source replacements overlap.
    #[error("overlapping source replacement at {}..{}, previous start {previous_start}", span.start.0, span.end.0)]
    InvalidTransformOverlap {
        /// Later replacement that overlaps a preceding one.
        span: Span,
        /// Start offset of the preceding replacement.
        previous_start: u32,
    },
}

/// Kind of value that [`CompileDiagnostic::CheckerFactsRequired`] cannot resolve.
///
/// Display spells the plural subject of the diagnostic message.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum CheckerFactsSubject {
    /// A non-local `style()` input value.
    #[error("non-local style() inputs")]
    StyleInput,
    /// A non-local or conditional ref.
    #[error("non-local or conditional refs")]
    Ref,
    /// A non-local or conditional ref projection.
    #[error("non-local or conditional ref projections")]
    RefProjection,
    /// A non-local keyframes receiver.
    #[error("non-local keyframes receivers")]
    KeyframesReceiver,
    /// A non-local view-transition receiver.
    #[error("non-local view transition receivers")]
    ViewTransitionReceiver,
}
