---
title: CLI
slug: docs/cli
description: Commands, options, file selection, exit codes, and output formats of the Stillwind CLI.
---

`@stillwind/cli` sorts utilities, reports lint findings, applies automatic fixes,
shows generated CSS, lists the project's design system, and starts the language server. It reads the same `stillwind.config.ts` as the
build integration and the editor.

```sh
vp i -D @stillwind/cli
```

To run the CLI in CI, see [Checks in the editor and CI](/docs/guides/lint-adoption).

## Commands

| Command               | Action                                                                 |
| --------------------- | ---------------------------------------------------------------------- |
| `stillwind check`     | Runs lint and utility sorting checks, and can fix and sort in one pass |
| `stillwind fmt`       | Sorts utilities                                                        |
| `stillwind lint`      | Reports lint findings, and can apply automatic fixes                   |
| `stillwind info`      | Shows the resolved project configuration                               |
| `stillwind inspect`   | Shows the CSS that source code generates                               |
| `stillwind theme`     | Lists the theme tokens of the project                                  |
| `stillwind utilities` | Checks or searches utilities                                           |
| `stillwind variants`  | Checks or searches variants                                            |
| `stillwind lsp`       | Starts the language server                                             |

`stillwind --help` lists the commands, and `stillwind <command> --help` lists the
options of a command. `stillwind --version` prints the package version. The short
forms of these options are `-h` and `-v`.

## stillwind check

```sh
vp exec stillwind check
vp exec stillwind check --fix
vp exec stillwind check --max-warnings 0
```

`check` runs lint checks and utility sorting checks in a single analysis pass,
and saves no files. It reports both lint findings and files whose utilities need
sorting, even when [prefer-sorted-utilities](/docs/lints/prefer-sorted-utilities)
is disabled.

| Option               | Effect                                                                  |
| -------------------- | ----------------------------------------------------------------------- |
| `--fix`              | Applies the enabled automatic fixes, sorts utilities, and saves changes |
| `--quiet`            | Hides warnings, and keeps their count in the summary                    |
| `--max-warnings <n>` | Fails when the number of warnings exceeds `n`, a non-negative integer   |
| `--limit <n>`        | Shows at most `n` diagnostics (`0` prints only the summary)             |
| `--no-cache`         | Analyzes every file without [stored results](#reuse-results)            |

`check` also accepts the [shared options](#shared-options) and
[globs](#select-files). The `files` format is not available.

`--fix` repeats automatic fixes until the file stops changing (up to ten passes per file, respecting
suppression comments), sorts utilities with the configured
[`sort` options](/docs/configuration#sorting), saves only changed files, and
reports findings for the final files.

## stillwind fmt

```sh
vp exec stillwind fmt
vp exec stillwind fmt --check
```

`fmt` sorts utilities with the configured theme and
[`sort` options](/docs/configuration#sorting), and saves the changed files. It keeps
the source layout and the spelling of each token. Lint severity and suppression
comments do not affect `fmt`.

`fmt` does not change whitespace. To format whitespace too, see
[Formatters](/docs/formatters).

| Option       | Effect                                                       |
| ------------ | ------------------------------------------------------------ |
| `--check`    | Reports the files that need sorting, and saves no files      |
| `--no-cache` | Analyzes every file without [stored results](#reuse-results) |

`fmt` also accepts the [shared options](#shared-options) and
[globs](#select-files).

Text output shows a status for each listed file and a summary.

## stillwind lint

```sh
vp exec stillwind lint
vp exec stillwind lint --fix
vp exec stillwind lint --max-warnings 0
```

`lint` reports findings and saves no files. Text output shows a `help:` message when
a finding has a suggested edit. Not every suggested edit is an automatic fix. A
`docs:` line gives the page that explains the rule or error. It is the page in the
installed `stillwind` package when the package has one, and otherwise the page on
this website.

| Option               | Effect                                                                |
| -------------------- | --------------------------------------------------------------------- |
| `--fix`              | Applies the enabled automatic fixes, and saves the changed files      |
| `--quiet`            | Hides warnings, and keeps their count in the summary                  |
| `--max-warnings <n>` | Fails when the number of warnings exceeds `n`, a non-negative integer |
| `--limit <n>`        | Shows at most `n` diagnostics (`0` prints only the summary)           |
| `--no-cache`         | Analyzes every file without [stored results](#reuse-results)          |

`lint` also accepts the [shared options](#shared-options) and
[globs](#select-files).

`--fix` respects suppression comments. It sorts utilities only when
[prefer-sorted-utilities](/docs/lints/prefer-sorted-utilities) is enabled. It
repeats until the files stop changing, with at most ten changing passes per file.
Findings and the exit code describe the files after the last pass.

`--max-warnings` counts distinct warnings in each project, including warnings that
`--quiet` hides. When hidden warnings exceed the limit, the CLI still prints the
reason for the failure.

## stillwind info

```sh
vp exec stillwind info
vp exec stillwind info --format json
```

`info` evaluates `stillwind.config.*` and reports each project's resolved root,
stylesheet path, target and exclude globs, matched file count, registered plugins,
sorting and `typeFacts` settings, and active lint rules (omitting rules set to `off`).
It compiles no source files and accepts no positional arguments.

`info` accepts the [shared options](#shared-options). The `files` format is not available.

## stillwind inspect

```sh
vp exec stillwind inspect src/Button.tsx
vp exec stillwind inspect src/Button.tsx:12
vp exec stillwind inspect src/Button.tsx:12:8
vp exec stillwind inspect 'src/**/*.tsx' src/App.tsx:30 --format json
```

`inspect` shows the CSS that [`style()`](/docs/macros/style) calls, keyframes, and
view transitions generate. The CSS writes the styled element as `&`, and it includes
the styles that the call composes. `inspect` saves no files.

Each target is a [path or glob](#select-files), and you can pass several targets.
Without a target, `inspect` covers every file that `files` selects.

| Suffix         | Selected CSS                                                  |
| -------------- | ------------------------------------------------------------- |
| None           | Every generated occurrence in the file                        |
| `:line`        | The occurrences that overlap the line                         |
| `:line:column` | The utility at the position, or else the occurrence around it |

Lines and columns count from one, and columns count UTF-16 code units. A suffix on a
glob applies to each matched file.

`inspect` does not accept stylesheets, and a glob skips them. A target that matches no
file fails the command.

The output lists the findings in the range of each occurrence. An occurrence with an
error is marked as failed, and `inspect` returns exit code `1`. A warning does not fail
the occurrence or change the exit code. With `unknown-utility` set to `warn`, an
occurrence stays valid even though its CSS omits the unknown utility, so check the
findings as well. A file with incomplete analysis has no occurrences in the output, and
`inspect` reports it as a failure.

The output shows the CSS of each occurrence and not the result of the cascade. Runtime
values and rules from other occurrences can still change the applied styles.

`inspect` also accepts the [shared options](#shared-options). The `files` format is
not available.

## stillwind theme

```sh
vp exec stillwind theme
vp exec stillwind theme 'color-*' spacing-panel
vp exec stillwind theme --source project
```

`theme` lists the active tokens of the CSS that the configuration selects. It reads no
source files, and `files` does not affect it.

Each argument selects tokens by name, and `*` matches any text. Write names without the
leading `--`, because the CLI reads `--color-*` as an option.

| Option              | Effect                                          |
| ------------------- | ----------------------------------------------- |
| `--source <origin>` | Shows only `project` tokens or `default` tokens |

`project` tokens come from an ordinary [`@theme`](/docs/at-rules/theme). `default` tokens
come from `@theme default` or from a plugin, and an ordinary `@theme` can override them.

Each token shows its value as written, including references to other tokens. When
the value references known theme tokens, text output appends the resolved value in
a comment and JSON output includes `resolvedValue`.

## stillwind utilities

```sh
vp exec stillwind utilities p-4 hover:bg-accent
vp exec stillwind utilities 'bg-*' '*-panel'
vp exec stillwind utilities 'p-*' --names-only
```

`utilities` shows the CSS of each utility. It reads no source files.

| Option         | Effect                                    |
| -------------- | ----------------------------------------- |
| `--names-only` | Lists matching names without CSS previews |

An argument without `*` is an exact check, and it can include variants, numeric values, and
arbitrary values. An unknown name shows the closest spelling when one is close enough. A valid
name also shows its canonical spelling when a different spelling produces the same CSS, so
`[padding:16px]` shows `p-4`. The `canonical` field of the JSON output contains that spelling.

An argument with `*` searches the names that editors complete, and a `*` inside brackets or
parentheses does not count. A search also includes placeholder patterns for functional
utilities' non-enumerable domains, such as `p-<number>` and `p-[<length-percentage>]` (`kind: "pattern"`
in JSON), so you can see which numeric or arbitrary values a family accepts before checking an
exact name. Without an argument, `utilities` lists every name.

## stillwind variants

```sh
vp exec stillwind variants hover
vp exec stillwind variants 'group-*' --names-only
```

`variants` shows the selectors and at-rules that each variant adds. Its arguments and
`--names-only` option work as in `utilities`. Write a variant name without the trailing `:`.

## stillwind lsp

```sh
vp exec stillwind lsp --stdio
```

`lsp` starts the [language server](/docs/editors#other-editors) over stdin and
stdout. `--stdio` is required, and stdout carries only protocol messages. `lsp`
accepts `--config`, but no globs.

## Shared options

`check`, `fmt`, `lint`, `info`, `inspect`, `theme`, `utilities`, and `variants` accept these options:

| Option                  | Effect                                              |
| ----------------------- | --------------------------------------------------- |
| `-c`, `--config <path>` | Uses this [configuration file](#select-files)       |
| `--format <format>`     | Selects the [output format](#output-formats)        |
| `--color <mode>`        | Controls [colors](#colors-and-links)                |
| `--hyperlinks <mode>`   | Controls [links to source files](#colors-and-links) |

An unknown option, a missing value, or an unsupported value returns exit code `2`.

## Reuse results

`check` and `lint` without `--fix`, and `fmt --check`, store the result of each file in
`node_modules/.cache/stillwind` in the directory of `stillwind.config.*`. A later run of these
commands reuses the result of a file while all of these stay the same:

- the configuration file and the files that it imports
- the stylesheets and plugin files of the project
- the files that TypeScript reads, and the paths where it looked for a file and found none
- the installed Stillwind and TypeScript packages, and the Svelte, Vue, and Astro converters
- the file itself and every source file that it imports, directly or indirectly

The CLI analyzes the other files again. It compares source files by content, and the other
files by size and modification time. A fresh checkout or install changes the modification
times, so it makes every file be analyzed again.

`--fix` and `fmt` without `--check` save files, so they analyze every file and keep no results.
The stored results do not grow without limit: a run removes the results of deleted files, and a
run that reuses no stored result keeps only its own results. `--no-cache` analyzes every file and
leaves the stored results unchanged. To remove the stored results, delete the directory.

## Select files

The CLI searches upward from the working directory for `stillwind.config.*`. In each
directory, it tries the extensions `ts`, `mts`, `cts`, `js`, `mjs`, `cjs`, and `json`
in that order. `--config` selects a file directly.

The CLI checks every file that `files` selects in each project, including files that
your application never imports. It can read other imported files for analysis, but
it does not change them.

Globs narrow this selection to some of these files. A glob is relative to each project
root, and it cannot add files outside `files`. You can pass several globs:

```sh
vp exec stillwind lint 'src/**/*.tsx' 'src/**/*.css'
```

A leading `./` is accepted. An absolute path selects that file when `files` includes
it. When nothing matches, the CLI returns exit code `2`.

## Saving files

`check --fix`, `fmt`, and `lint --fix` work out the changes for all selected files before they save
the first file. The CLI then saves only the files whose content changed, so
modification times of other files stay the same.

Outside edited ranges, UTF-8 BOMs, line endings, and trailing newlines stay intact.
Files must contain valid UTF-8.

When something fails:

- A file that cannot be read, analyzed, or rewritten stays unchanged. The CLI
  continues with the other files, even after a saving failure.
- A file that changed while the CLI worked is rejected and stays as it is.
- A configuration or CSS failure affects every file that needs that configuration
  or CSS.
- When projects overlap, every project that owns a file must produce the same final
  text.

The CLI reports all failures and all saved files, and it returns exit code `2`.

## Exit codes

| Code | Meaning                                                                                                                                                                                                                                                              |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0`  | The command succeeded. `check` and `lint` may still report warnings when you set no `--max-warnings` limit                                                                                                                                                           |
| `1`  | `check` or `fmt --check` found files to sort, `check` or `lint` found errors, the warnings exceeded `--max-warnings`, `inspect` found a failed occurrence or no occurrence, or `theme`, `utilities`, or `variants` found an unknown name or a target without a match |
| `2`  | The options were invalid, no files matched, or configuration, analysis, or file access failed                                                                                                                                                                        |

Code `2` takes priority over code `1`.

## Output formats

| Format   | Output                                                                                |
| -------- | ------------------------------------------------------------------------------------- |
| `text`   | Messages for reading in a terminal; the default outside GitHub Actions                |
| `github` | Annotations that link findings to files; the default when `GITHUB_ACTIONS=true`       |
| `json`   | [One JSON object](#json-output) for scripts and AI agents                             |
| `files`  | One path per line for each file that `fmt` changes or needs to change; only for `fmt` |

Results use stdout, and execution failures in `text` and `files` formats use stderr.
Configuration logs use stderr in every format. Only `text` output contains colors
and links.

### Positions and paths

`text` and `github` output count lines and columns from one. Columns count UTF-16
code units.

`text` paths are relative to the working directory. `github` paths are relative to
`GITHUB_WORKSPACE`, or to the working directory when that variable is not set.
A path on another filesystem volume stays absolute.

### Source excerpts

A finding at a source range shows a source excerpt, related locations, notes, and
suggestions. Excerpts show tabs as four spaces, and they align wide characters and
emoji. A long range shows its first four lines.

A finding about a whole document has no position or excerpt. The CLI also omits the
excerpt when it cannot read the source, or when the source changed after the
analysis.

## Colors and links

`--color` and `--hyperlinks` accept `auto`, `always`, and `never`. `always` and
`never` ignore the environment.

With `--color auto`, the CLI uses colors in terminals and supported CI logs. It
respects `NO_COLOR`, `FORCE_COLOR`, and `TERM=dumb`.

`--hyperlinks` controls OSC 8 links, which open local source files from the
terminal. With `auto`, the CLI uses them in recognized terminals, including VS Code
and Windows Terminal, and not in CI or redirected output. Terminals without OSC 8
support can still detect the printed `path:line:column` locations.

## JSON output

`--format json` prints one object with the same fields in every case, including
failures:

```json
{
  "command": "lint",
  "config": "/project/stillwind.config.ts",
  "diagnostics": [],
  "failures": [],
  "changed": [],
  "previews": [],
  "projects": [],
  "tokens": [],
  "candidates": [],
  "unmatched": [],
  "summary": {
    "files": 1,
    "errors": 0,
    "warnings": 0,
    "failures": 0,
    "changed": 0,
    "previews": 0,
    "invalidPreviews": 0,
    "projects": 0,
    "tokens": 0,
    "candidates": 0,
    "invalidCandidates": 0,
    "unmatched": 0,
    "autofixable": 0,
    "suggestions": 0,
    "omittedDiagnostics": 0,
    "byCode": {},
    "warningLimitExceeded": false
  },
  "exitCode": 0
}
```

| Field         | Value                                                                                                            |
| ------------- | ---------------------------------------------------------------------------------------------------------------- |
| `command`     | The command name, or `null` when the CLI failed before it selected a command                                     |
| `config`      | The configuration path, or `null` when the CLI failed before the analysis                                        |
| `diagnostics` | The findings; `--quiet` removes warnings and `--limit` truncates this list                                       |
| `failures`    | The execution failures                                                                                           |
| `changed`     | The files that the command changed; with `check` (without `--fix`) or `fmt --check`, the files that need sorting |
| `previews`    | The generated CSS that `inspect` selected; empty for other commands                                              |
| `projects`    | The resolved project configurations that `info` reported; empty for other commands                               |
| `tokens`      | The tokens that `theme` selected; empty for other commands                                                       |
| `candidates`  | The names that `utilities` or `variants` selected; empty for other commands                                      |
| `unmatched`   | The arguments of `theme`, `utilities`, or `variants` without a match in any project                              |
| `summary`     | Counts for the fields above; includes full `errors`, `warnings`, `byCode`, and `omittedDiagnostics` counts       |
| `exitCode`    | The [exit code](#exit-codes)                                                                                     |

Each diagnostic contains `project`, a zero-based project index, `file` (a slash-separated path
relative to the working directory, or absolute on another filesystem volume), 1-based `line` and
`column` for range diagnostics (omitted for document-level diagnostics), and `report`. The
report contains the message, its zero-based locations, notes, and suggested edits (`actions`).
Each action has an `autofix` boolean: `true` when `--fix` applies it automatically,
and `false` for manual suggestions. `summary.autofixable` counts diagnostics with an
automatic fix, `summary.suggestions` counts diagnostics with manual suggestions,
`summary.omittedDiagnostics` counts diagnostics omitted by `--limit`, and `summary.byCode`
aggregates `{ errors, warnings, autofixable, docs? }` per diagnostic code across all findings
before `--quiet` or `--limit` filtering.

When `inspect` returns no previews and no execution failures, `emptyReason` explains why:
`"no-styles"`, `"line-out-of-range"`, `"column-out-of-range"`, or `"no-match-at-position"`.

`docs` names the page that explains the report code. It is the absolute path of the page in
the installed `stillwind` package, which matches that version. When the package has no such
page, `docs` is the URL of the page on this website. A code without a page has no `docs`.
Findings in `previews` contain `docs` in the same way.

Each failure contains `message` and `details`, and it can contain `project` and
`file`. `details` lists the dependency problems that caused the failure.

Each preview contains `project`, `file`, 1-based `line` and `column`, `location`, `source`,
`css`, `valid`, and `diagnostics`. `location` contains the zero-based range of the occurrence,
and `source` contains the text of that range. `diagnostics` lists the `severity`, `code`, and
`message` of each finding in the range. `valid` is `false` when the list contains an error or
when a style that the occurrence requires failed. `css` can be empty for an occurrence with
findings, and it is empty when `documentation` describes a marker class. `runtimeNames` lists
the runtime expressions that supply view-transition names, and it is absent when there are none.

Each token contains `project`, `name`, `value`, `source`, and `inline`, and
`resolvedValue` when `value` references known theme tokens. `inline` is `true`
when utilities write the value of the token instead of a reference to it.

Each candidate contains `project`, `name`, `kind`, `valid`, and `css`. `kind` is `"utility"`,
`"variant"`, `"marker"`, or `"pattern"`, and `css` is empty for an unknown name, a pattern,
a marker class without CSS, or `--names-only`. An unknown name can contain `suggestion`, the
closest valid spelling.

Paths in `config`, `changed`, and `failures` are absolute; `file` on diagnostics and previews is
relative to the working directory with `/` separators. Nested `location` objects in reports and
previews use URIs and zero-based UTF-16 positions, and their ends are exclusive.
