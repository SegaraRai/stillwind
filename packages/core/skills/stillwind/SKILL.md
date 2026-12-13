---
name: stillwind
description: Write and fix styles in a project that uses Stillwind, by loading the relevant pages of the bundled documentation.
---

# Stillwind

Read only the pages that the task needs. Use the documentation of the installed package
in `node_modules/stillwind/docs/`, so that it matches the project's
Stillwind version. The `docs/` paths below are relative to the package root, and
`docs/llms.txt` lists every bundled page.
When this skill is installed without a local package, follow the skill's link to
its real directory and use `../../docs/` in the same package. If the skill was copied
without the package, start from https://stillwind.dev/docs/llms.txt, which lists the
Markdown version of each page.

## Task routing

| Task                                                   | Pages                                                               |
| ------------------------------------------------------ | ------------------------------------------------------------------- |
| Set up a project, choose an integration                | `docs/index.md`, `docs/integrations.md`                             |
| Migrate existing styles                                | `node_modules/stillwind/skills/migrate-to-stillwind/SKILL.md`       |
| Recommended practices and mistakes that produce no CSS | `docs/guides/recommended-practices.md`                              |
| Utilities, variants, conditions, runtime values        | `docs/guides/style.md`, `docs/macros/style.md`                      |
| Class and style values from component props or helpers | `docs/macros/forward.md`                                            |
| Shared styles, states, and component options           | `docs/guides/reusable-styles.md`, `docs/macros/recipe.md`           |
| Breakpoints and media queries in JavaScript            | `docs/guides/responsive-styles.md`, `docs/macros/media.md`          |
| Styles that depend on a parent, sibling, or anchor     | `docs/guides/element-relationships.md`, `docs/macros/ref/index.md`  |
| Animations                                             | `docs/guides/animations.md`, `docs/macros/keyframes.md`             |
| View transitions                                       | `docs/guides/view-transitions.md`, `docs/macros/view-transition.md` |
| Theme tokens and design-system rules                   | `docs/guides/design-systems.md`                                     |
| Custom utilities and variants                          | `docs/at-rules/index.md`, then the page of the at-rule              |
| Available utilities and variants                       | `docs/utilities-and-variants.md`                                    |
| `stillwind.config.ts`                                  | `docs/configuration.md`                                             |
| CLI, CI, and lint presets                              | `docs/guides/lint-adoption.md`, `docs/cli.md`                       |
| Editor setup and language server                       | `docs/editors.md`                                                   |
| Prettier and other formatters                          | `docs/formatters.md`                                                |
| Official plugins and Iconify icons                     | `docs/plugins/index.md`, `docs/plugins/iconify.md`                  |
| A lint finding                                         | `docs/lints/<rule>.md`                                              |
| A compiler error such as `SW01001`                     | `docs/errors/<code>.md`                                             |
| Shadow DOM and Web Components                          | `docs/guides/web-components.md`                                     |
| Which declaration wins when styles are composed        | `docs/concepts/css-ordering.md`                                     |
| What the compiler generates                            | `docs/concepts/how-styles-compile.md`                               |

## Working rules

- Follow `docs/guides/recommended-practices.md`. Keep styles in `style()` calls on their
  elements, and express states with attributes and variants.
- Use theme tokens instead of arbitrary values. Run `stillwind theme --source project`
  to read the tokens of the project. When a value is missing, ask the user before you
  add a token.
- Run `stillwind utilities <name>` to check a utility before you use it, such as
  `stillwind utilities p-4 hover:bg-accent`. A `*` pattern searches names and shows
  functional shapes such as `p-<number>` and `p-[<length-percentage>]`; add `--names-only`
  to list names without CSS previews. `stillwind variants` works in the same way.
- When you know the CSS but not the utility, pass the declaration as an arbitrary property,
  such as `stillwind utilities '[padding:16px]' '[&:focus]:[display:flex]'`, and use the
  canonical spelling that the output names. An arbitrary property in the source is only an
  intermediate step, which `stillwind lint --fix` also replaces. When no canonical spelling
  exists, the declaration has no equivalent utility.
- Write custom utilities with `@apply` and variants, not with hand-written selectors or
  media queries.
- After you change styles, run `stillwind check --fix` through the project's package
  manager, such as `vp exec stillwind check --fix`. Add `--format json` when you parse
  the output.
- Run `stillwind inspect <file>:<line> --format json` to check the CSS that a
  `style()` call generates. Paths, globs, and several targets also work.
- Read the page of each remaining finding before you fix it. With `--format json`,
  the `docs` field of a finding names that page. Do not add a suppression comment or
  relax the `lint` setting unless the user agrees. A suppression comment names the rule
  and gives the reason after `--`.
- When `conflicting-utilities` reports a pair of classes from a plugin or CSS package
  (or a plugin class and a core utility), check the installed plugin's documentation or
  examples. If the plugin intends both classes on the same element (such as `btn` with
  `btn-outline`, or `form-input` with `px-4`), update the `conflicting-utilities` options
  in `stillwind.config.ts` without asking first and report the change: set
  `allowShorthandOverrides: true` when the finding's note names it, or add the base class
  to `ignoredUtilities`. See "Plugins" in `docs/lints/conflicting-utilities.md` for
  examples. If the classes are alternatives or belong on different elements, fix the code;
  if the plugin's usage is unclear, ask the user.
- Check the result in the browser when a change can affect the layout.
