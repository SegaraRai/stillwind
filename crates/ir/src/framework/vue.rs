//! Vue adapter policy and its content mapper projection rewrite.
//!
//! Vue SFC sources reach the analyzer through a converter, so the policy has to tell
//! synthetic wrappers apart from user code. The frontend validates these candidates
//! against the converter map before retaining expressions or ignoring import reads.
//! Plain Vue JSX uses the same props and runtime without projection normalization.

use super::{
    AdapterKind, ForwardSupport, FrameworkSpec, OutputFormat, ProjectionDecision,
    ProjectionExpression,
};

/// Vue uses `class` and object styles in both SFC templates and JSX.
pub(super) const SPEC: FrameworkSpec = FrameworkSpec {
    id: AdapterKind::Vue,
    macro_import: "stillwind/vue",
    output: OutputFormat::ClassObject,
    forward: ForwardSupport::StyleArrays,
    projected_input: true,
    normalize,
};

/// Recognizes the wrappers that `@vue/content-mapper` adds to a compiled SFC script.
///
/// The frontend must validate source correspondence before applying the decision.
fn normalize(expression: ProjectionExpression<'_>) -> ProjectionDecision {
    match expression {
        ProjectionExpression::SyntheticTypeAlias {
            name: "__VLS_Scope",
            definition,
        } if definition.starts_with(
            "typeof __VLS_ctx & __VLS_helpers.__VLS_Globals & import('vue').ShallowUnwrapRef<{",
        ) =>
        {
            ProjectionDecision::IgnoreReferences
        }
        ProjectionExpression::Member {
            receiver: "__VLS_ctx",
            whole,
            property,
            optional: false,
            runtime,
            ..
        } => ProjectionDecision::Keep {
            whole,
            retained: property,
            checker: runtime.then_some(whole),
        },
        ProjectionExpression::Member {
            whole,
            object,
            property_name: "value",
            optional: false,
            runtime,
            ..
        } => ProjectionDecision::Keep {
            whole,
            retained: object,
            checker: runtime.then_some(whole),
        },
        ProjectionExpression::ExpandedShorthand {
            whole,
            value,
            key_name,
            value_name,
            ..
        } if key_name == value_name => ProjectionDecision::Keep {
            whole,
            retained: value,
            checker: Some(value),
        },
        // The code generator copies the props of a component element into a name list and
        // a constructor call for type inference, and maps only the props of the element.
        ProjectionExpression::Call {
            callee: "__VLS_helpers.ftNames",
            ..
        } => ProjectionDecision::IgnoreReferences,
        ProjectionExpression::Construction { callee }
            if callee.starts_with("(null! as __VLS_helpers.__VLS_Constructable<")
                || callee.starts_with("(/** @type {__VLS_helpers.__VLS_Constructable<") =>
        {
            ProjectionDecision::IgnoreReferences
        }
        // The template reads each setup binding through `unwrap`, which returns the unwrapped
        // value as the only element of a tuple.
        ProjectionExpression::Call {
            callee: "__VLS_helpers.unwrap",
            whole,
            value,
            witness:
                ", null! as import('vue').Ref<unknown>)[0]"
                | ", /** @type {import('vue').Ref<unknown>} */ (/** @type {any} */ (null)))[0]",
        } => ProjectionDecision::Keep {
            whole,
            retained: value,
            checker: Some(whole),
        },
        ProjectionExpression::ConstructorOperand { whole, operand } => ProjectionDecision::Keep {
            whole,
            retained: operand,
            checker: Some(whole),
        },
        _ => ProjectionDecision::Preserve,
    }
}
