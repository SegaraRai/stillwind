import { useEffect, useRef, useState } from "react";
import { style } from "stillwind/react";
import type * as vscode from "vscode";

import { ApplicationBuilder, type ApplicationBuild } from "./build/client.ts";
import { useColorTheme } from "./color-theme.ts";
import { fileIcon, getFileInfo } from "./file-info.ts";
import { PreviewChannel, previewDocument } from "./preview/channel.ts";
import { URL_DOCS, URL_WEBSITE } from "./site.ts";
import { Explorer } from "./workbench/explorer.tsx";
import { Panel, type PanelTab } from "./workbench/panel.tsx";
import { countProblems, type Problem } from "./workbench/problems.tsx";
import { ResultPane, selectOutput, type ResultTab, type Viewport } from "./workbench/results.tsx";
import { Sash } from "./workbench/sash.tsx";
import { OutputChannels, type ChannelEntry } from "./workspace/channels.ts";
import { applyEditorTheme, PlaygroundWorkspace } from "./workspace/editor.ts";
import { formatSource } from "./workspace/formatter.ts";
import { OutputView } from "./workspace/output.ts";
import { encodeState } from "./workspace/permalink.ts";
import { presets } from "./workspace/presets.ts";
import { captureState, resolveStart, type Start } from "./workspace/start.ts";

const workbenchTab = style("workbench-tab");

const navLink = style(
  "inline-flex items-center text-muted whitespace-nowrap rounded-control hover:text-foreground",
);

const LAYOUT_STORAGE_KEY = "stillwind:play:layout";

function readSavedLayout(): {
  sidebar?: number;
  results?: number;
  panel?: number;
  panelCollapsed?: boolean;
} {
  try {
    const raw = localStorage.getItem(LAYOUT_STORAGE_KEY);
    return raw ? (JSON.parse(raw) as ReturnType<typeof readSavedLayout>) : {};
  } catch {
    return {};
  }
}

/** Preference that the theme button selects next. */
const nextTheme = {
  system: "light",
  light: "dark",
  dark: "system",
} as const;

/**
 * Renders the whole playground. It reads browser state while rendering, so the page mounts it
 * only on the client.
 */
export default function Playground() {
  const editor = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLIFrameElement>(null);
  const outputHost = useRef<HTMLDivElement>(null);
  const workspace = useRef<PlaygroundWorkspace>(undefined);
  const outputView = useRef<OutputView>(undefined);
  const channelHost = useRef<HTMLDivElement>(null);
  const channelView = useRef<OutputChannels>(undefined);
  const [panelTab, setPanelTab] = useState<PanelTab>("problems");
  const [channels, setChannels] = useState<ChannelEntry[]>([]);
  const [channel, setChannel] = useState<string>();
  const [outputReady, setOutputReady] = useState(false);
  const theme = useColorTheme();
  const [fixable, setFixable] = useState(false);
  const [files, setFiles] = useState<string[]>([]);
  const [active, setActive] = useState("/workspace/App.tsx");
  const [status, setStatus] = useState("Starting language services");
  const [error, setError] = useState<string>();
  const [result, setResult] = useState<ApplicationBuild>();
  const [problems, setProblems] = useState<Problem[]>([]);
  const [tab, setTab] = useState<ResultTab>("preview");
  // Below the inline breakpoint, the workbench shows one view at a time. The panel views also
  // select the panel tab, because the panel hides its own tabs there.
  const [view, setView] = useState<"code" | "preview" | PanelTab>("code");
  const viewNav = useRef<HTMLElement>(null);
  const [filesOpen, setFilesOpen] = useState(false);
  const [viewport, setViewport] = useState<Viewport>("desktop");
  const defaultSidebar = 224;
  const defaultResults = () => Math.max(480, Math.round(window.innerWidth * 0.38));
  const defaultPanel = 176;
  const [sidebar, setSidebar] = useState(() => readSavedLayout().sidebar ?? defaultSidebar);
  const [results, setResults] = useState(() => readSavedLayout().results ?? defaultResults());
  const [panel, setPanel] = useState(() => readSavedLayout().panel ?? defaultPanel);
  const [panelCollapsed, setPanelCollapsed] = useState(
    () => readSavedLayout().panelCollapsed ?? false,
  );
  const [pendingPreset, setPendingPreset] = useState<{ id: string; title: string }>();
  const confirmDialog = useRef<HTMLDialogElement>(null);
  const [formatted, setFormatted] = useState(false);
  const [start, setStart] = useState<Start>();
  const [notice, setNotice] = useState<string>();
  const [shared, setShared] = useState(false);

  const output = tab === "preview" ? undefined : selectOutput(tab, active, result);

  useEffect(() => {
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let builder: ApplicationBuilder | undefined;
    let channel: PreviewChannel | undefined;
    let diagnostics: vscode.Disposable | undefined;
    let sequence = 0;
    let running = false;
    let dirty = false;
    const build = async () => {
      if (disposed || !builder || !workspace.current) {
        return;
      }
      if (running) {
        dirty = true;
        return;
      }
      running = true;
      dirty = false;
      const revision = ++sequence;
      setStatus("Compiling");
      try {
        const reload = await workspace.current.saveSettings();
        const next = await builder.build(reload);
        if (!disposed && !dirty) {
          setResult(next);
          setError(undefined);
          setStatus("Ready");
          channel?.update({ revision, code: next.code, css: next.css });
        }
      } catch (error) {
        if (!disposed && !dirty) {
          setError(error instanceof Error ? error.message : String(error));
          setStatus("Build error");
        }
      } finally {
        running = false;
        if (dirty && !disposed) {
          schedule();
        }
      }
    };
    const schedule = () => {
      dirty = true;
      clearTimeout(timer);
      timer = setTimeout(() => void build(), 300);
    };
    void (async () => {
      try {
        const opened = await resolveStart(location.hash);
        setStart(opened);
        setNotice(opened.notice);
        const current = await PlaygroundWorkspace.open(opened.files);
        if (disposed) {
          current.dispose();
          return;
        }
        workspace.current = current;
        current.mount(editor.current!, () => {
          setFiles([...current.files.keys()]);
          schedule();
        });
        setFiles([...current.files.keys()]);
        current.select(opened.active);
        setActive(opened.active);
        outputView.current = new OutputView(outputHost.current!);
        const listChannels = () => setChannels(channelView.current?.list() ?? []);
        channelView.current = new OutputChannels(channelHost.current!, listChannels, (id) => {
          setPanelTab("output");
          setChannel(id);
          setView("output");
        });
        listChannels();
        setOutputReady(true);
        const refreshDiagnostics = () =>
          setProblems(
            current.api.languages
              .getDiagnostics()
              .flatMap(([uri, values]) => values.map((diagnostic) => ({ uri, diagnostic }))),
          );
        diagnostics = current.api.languages.onDidChangeDiagnostics(refreshDiagnostics);
        channel = new PreviewChannel(frame.current!, (message) => {
          setError(message);
          setStatus("Runtime error");
        });
        const runtime = await fetch(
          new URL(import.meta.env.BASE_URL + "preview-runtime.js", location.origin),
        ).then((response) => response.text());
        frame.current!.srcdoc = previewDocument(runtime);
        builder = new ApplicationBuilder(current.api);
        await build();
        refreshDiagnostics();
      } catch (error) {
        if (!disposed) {
          setError(error instanceof Error ? error.message : String(error));
          setStatus("Startup error");
        }
      }
    })();
    return () => {
      disposed = true;
      clearTimeout(timer);
      diagnostics?.dispose();
      builder?.dispose();
      channel?.dispose();
      outputView.current?.dispose();
      channelView.current?.dispose();
      workspace.current?.dispose();
    };
  }, []);

  useEffect(() => {
    if (!output || !outputReady) {
      return;
    }
    let current = true;
    void (async () => {
      // The compiler emits compact CSS, so the view shows it formatted with Prettier.
      const text =
        output.generated && output.language === "css"
          ? await formatSource(output.text, "css", { insertSpaces: true, tabSize: 2 }).catch(
              () => output.text,
            )
          : output.text;
      if (current) {
        await outputView.current?.show(output.id, output.language, text);
      }
    })();
    return () => {
      current = false;
    };
  }, [output?.id, output?.language, output?.text, output?.generated, outputReady]);

  // The panel shows the Stillwind channel until the user selects another channel, and falls back
  // to the first channel when the selected channel is removed.
  useEffect(() => {
    if (!channels.some(({ id }) => id === channel)) {
      setChannel((channels.find(({ label }) => label === "Stillwind") ?? channels[0])?.id);
    }
  }, [channels, channel]);

  useEffect(() => {
    if (channel) {
      void channelView.current?.show(channel);
    }
  }, [channel]);

  // A view selected outside the bar, such as Output after "Go to output", can be scrolled out.
  useEffect(() => {
    viewNav.current?.querySelector("[aria-pressed=true]")?.scrollIntoView({
      block: "nearest",
      inline: "nearest",
    });
  }, [view]);

  // Diagnostics change after edits and fixes, so they also signal changes in the fix actions.
  useEffect(() => {
    let current = true;
    void workspace.current
      ?.fixes(active)
      .then((fixes) => current && setFixable(fixes.length > 0))
      .catch(() => current && setFixable(false));
    return () => {
      current = false;
    };
  }, [active, problems]);

  // The root element's color scheme changes before this effect runs, so the editors read the
  // tokens of the new scheme. The initial theme is applied when the workspace opens.
  useEffect(() => {
    if (outputReady) {
      void applyEditorTheme();
    }
  }, [theme.scheme]);

  const select = (file: string, range?: vscode.Range) => {
    setActive(file);
    setView("code");
    setFilesOpen(false);
    workspace.current?.select(file, range);
  };

  const add = async (name: string) => {
    if (!workspace.current) {
      return;
    }
    const file = await workspace.current.add(name);
    setFiles([...workspace.current.files.keys()]);
    select(file);
  };

  const renameFile = async (file: string, name: string) => {
    if (!workspace.current) {
      return;
    }
    const renamed = await workspace.current.rename(file, name);
    setFiles([...workspace.current.files.keys()]);
    select(renamed);
  };

  const deleteFileEntry = async (file: string) => {
    if (!workspace.current) {
      return;
    }
    try {
      const next = await workspace.current.remove(file);
      setFiles([...workspace.current.files.keys()]);
      if (active === file) {
        select(next);
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  useEffect(() => {
    try {
      localStorage.setItem(
        LAYOUT_STORAGE_KEY,
        JSON.stringify({ sidebar, results, panel, panelCollapsed }),
      );
    } catch {}
  }, [sidebar, results, panel, panelCollapsed]);

  useEffect(() => {
    const dialog = confirmDialog.current;
    if (!dialog) {
      return;
    }
    if (pendingPreset && !dialog.open) {
      dialog.showModal();
    } else if (!pendingPreset && dialog.open) {
      dialog.close();
    }
  }, [pendingPreset]);

  // A pasted link or an edited fragment selects another workspace, which needs a new page load.
  useEffect(() => {
    const reload = () => location.reload();
    window.addEventListener("hashchange", reload);
    return () => window.removeEventListener("hashchange", reload);
  }, []);

  useEffect(() => {
    if (!shared) {
      return;
    }
    const timer = setTimeout(() => setShared(false), 2000);
    return () => clearTimeout(timer);
  }, [shared]);

  useEffect(() => {
    if (!formatted) {
      return;
    }
    const timer = setTimeout(() => setFormatted(false), 1500);
    return () => clearTimeout(timer);
  }, [formatted]);

  useEffect(() => {
    if (!filesOpen) {
      return;
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setFilesOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [filesOpen]);

  /** Opens a preset in a new page load, after confirming that edits may be discarded. */
  const openPreset = (id: string) => {
    const current = workspace.current?.files;
    const original = start?.preset.files;
    const modified =
      current !== undefined &&
      original !== undefined &&
      (current.size !== original.size ||
        [...current].some(([path, text]) => original.get(path) !== text));
    const title = presets.find((preset) => preset.id === id)?.title ?? id;
    if (modified) {
      setPendingPreset({ id, title });
      return;
    }
    location.hash = `preset=${id}`;
    location.reload();
  };

  const share = async () => {
    if (!start || !workspace.current) {
      return;
    }
    try {
      const data = await encodeState(captureState(start.preset, workspace.current.files, active));
      history.replaceState(null, "", `#code=${data}`);
      await navigator.clipboard.writeText(location.href);
      setShared(true);
    } catch (error) {
      setError(String(error));
    }
  };

  const { errors, warnings } = countProblems(problems);
  const relative = active.replace("/workspace/", "");
  const segments = ["workspace", ...relative.split("/")];

  return (
    <div
      {...style(
        "grid block-dvh grid-cols-[minmax(0,1fr)]",
        notice
          ? "grid-rows-[auto_auto_minmax(0,1fr)_auto_auto]"
          : "grid-rows-[auto_minmax(0,1fr)_auto_auto]",
      )}
    >
      <header
        {...style({
          "": "flex px-4 min-block-16 flex-wrap items-center gap-x-4 bg-background border-divider border-be",
          "max-inline:": "px-3 gap-x-2",
        })}
      >
        <span {...style("flex items-center gap-3 text-foreground select-none max-header:order-0")}>
          <a
            href={URL_WEBSITE}
            target="_blank"
            aria-label="Stillwind home"
            {...style("inline-flex items-center rounded-control")}
          >
            <span aria-hidden="true" {...style("text-heading stillwind-logo")} />
          </a>
          <span aria-hidden="true" {...style("block-5 border-border border-s")} />
          <span {...style("text-heading-small text-muted font-medium")}>Playground</span>
        </span>
        {/* Below the header breakpoint, the controls move into a popover menu. */}
        <button
          type="button"
          popoverTarget="header-menu"
          aria-label="Menu"
          title="Menu"
          {...style("order-2 icon-button header:hidden")}
        >
          <span aria-hidden="true" {...style("icon-control icon-lucide--menu")} />
        </button>
        <div
          id="header-menu"
          popover="auto"
          {...style({
            "header:": "contents",
            "max-header:":
              "fixed inset-s-auto inset-e-2 inset-bs-15 inset-be-auto m-0 p-2 min-inline-56 text-foreground bg-surface rounded-panel border border-border shadow-overlay",
            "max-header:open:": "flex flex-col items-stretch gap-1",
          })}
        >
          <select
            aria-label="Preset"
            value={start?.preset.id ?? presets[0].id}
            disabled={!start}
            onChange={(event) => openPreset(event.target.value)}
            {...style(
              "px-2 block-6.5 text-caption text-foreground bg-surface rounded-control border border-divider cursor-pointer disabled:cursor-default",
            )}
          >
            {presets.map((preset) => (
              <option key={preset.id} value={preset.id}>
                {preset.title}
              </option>
            ))}
          </select>
          <button
            type="button"
            title="Discard changes and reopen the preset"
            disabled={!start}
            onClick={() => start && openPreset(start.preset.id)}
            {...style("select-none text-button", "max-header:block-8")}
          >
            <span aria-hidden="true" {...style("icon-inline icon-lucide--rotate-ccw")} />
            <span>Reset</span>
          </button>
          <button
            type="button"
            title="Copy a link that restores this workspace"
            disabled={!start}
            onClick={() => void share()}
            {...style("select-none text-button", "max-header:block-8")}
          >
            <span
              aria-hidden="true"
              {...style(
                "icon-inline",
                shared ? "icon-lucide--check text-success" : "icon-lucide--link",
              )}
            />
            <span>{shared ? "Link copied" : "Share"}</span>
          </button>
          <nav
            aria-label="Main navigation"
            {...style({
              "": "flex ms-auto items-center gap-5 text-ui max-header:ms-0",
              "max-header:": "mbs-1 pbs-1 flex-col items-stretch gap-0 border-divider border-bs",
            })}
          >
            <a
              href={URL_DOCS}
              target="_blank"
              {...style(navLink, "max-header:px-2 max-header:block-8")}
            >
              Docs
            </a>
            <a
              href="https://github.com/SegaraRai/stillwind"
              target="_blank"
              {...style(navLink, "gap-2 max-header:px-2 max-header:block-8")}
            >
              <span aria-hidden="true" {...style("icon-simple-icons--github")} />
              <span>GitHub</span>
            </a>
          </nav>
        </div>
        <button
          type="button"
          aria-label={`Color theme: ${theme.preference}. Switch to ${nextTheme[theme.preference]}.`}
          title={`Color theme: ${theme.preference}. Switch to ${nextTheme[theme.preference]}.`}
          onClick={theme.cycle}
          {...style("icon-button max-header:ms-auto max-header:order-1")}
        >
          <span
            aria-hidden="true"
            {...style(
              "icon-control",
              {
                system: "icon-lucide--monitor",
                light: "icon-lucide--sun",
                dark: "icon-lucide--moon",
              }[theme.preference],
            )}
          />
        </button>
      </header>
      {notice && (
        <div
          role="note"
          {...style(
            "flex px-4 py-1.5 items-center gap-2 text-caption text-warning bg-background border-divider border-be",
          )}
        >
          <span aria-hidden="true" {...style("icon-inline icon-lucide--triangle-alert shrink-0")} />
          <span {...style("min-inline-0 flex-1")}>{notice}</span>
          <button
            type="button"
            aria-label="Dismiss"
            onClick={() => setNotice(undefined)}
            {...style("shrink-0 icon-button")}
          >
            <span aria-hidden="true" {...style("icon-inline icon-lucide--x")} />
          </button>
        </div>
      )}
      <div
        {...style({
          "": "grid min-block-0 grid-cols-[minmax(0,var(--sidebar))_minmax(0,1fr)]",
          "max-inline:": "grid-cols-1 grid-rows-[minmax(0,1fr)]",
          "--sidebar": `${sidebar}px`,
        })}
      >
        <div
          {...style({
            "": "grid min-block-0 min-inline-0",
            // The explorer covers the workbench as a drawer.
            "max-inline:": ["z-10 col-start-1 row-start-1", !filesOpen && "hidden"],
          })}
        >
          <Explorer
            files={files}
            active={active}
            ready={start != null}
            onSelect={select}
            onAdd={add}
            onRename={renameFile}
            onDelete={deleteFileEntry}
            onClose={() => setFilesOpen(false)}
          />
        </div>
        <div
          {...style({
            "": "relative grid min-block-0 min-inline-0 grid-rows-[minmax(0,1fr)_var(--panel)] border-divider border-s",
            "max-workbench:": panelCollapsed
              ? "grid-rows-[minmax(0,1fr)_2.25rem]"
              : "grid-rows-[minmax(0,1fr)_10rem]",
            "max-inline:": "col-start-1 row-start-1 grid-rows-[minmax(0,1fr)] border-s-0",
            "--panel": panelCollapsed ? "2.25rem" : `${panel}px`,
          })}
        >
          <Sash
            label="Resize explorer"
            orientation="vertical"
            hideBelow="inline"
            value={sidebar}
            min={160}
            max={480}
            direction={1}
            onChange={setSidebar}
            onReset={() => setSidebar(defaultSidebar)}
          />
          <div
            {...style({
              "": "grid min-block-0 grid-cols-[minmax(0,1fr)_minmax(20rem,min(var(--results),calc(100%-20rem)))]",
              "max-workbench:": "grid-cols-1 grid-rows-2",
              "max-inline:": [
                "grid-rows-[minmax(0,1fr)]",
                (view === "problems" || view === "output") && "hidden",
              ],
              "--results": `${results}px`,
            })}
          >
            <section
              aria-label="Editor"
              {...style(
                "flex min-block-0 min-inline-0 flex-col bg-editor",
                view !== "code" && "max-inline:hidden",
              )}
            >
              <div
                {...style(
                  "flex block-9 shrink-0 items-stretch bg-background border-divider border-be",
                )}
              >
                <button
                  type="button"
                  aria-label="Files"
                  title="Files"
                  aria-expanded={filesOpen}
                  onClick={() => setFilesOpen(!filesOpen)}
                  {...style("ms-1 self-center icon-button inline:hidden")}
                >
                  <span aria-hidden="true" {...style("icon-control icon-lucide--folder-tree")} />
                </button>
                <div {...style("flex items-stretch select-none")}>
                  <div data-active {...style(workbenchTab, "cursor-default")}>
                    <span
                      aria-hidden="true"
                      data-type={getFileInfo(active).type}
                      {...style(fileIcon, "icon-control shrink-0")}
                    />
                    {segments.at(-1)}
                  </div>
                </div>
                <div {...style("flex px-2 flex-1 items-center justify-end gap-1")}>
                  <button
                    type="button"
                    title="Format this file"
                    disabled={!start}
                    onClick={async () => {
                      try {
                        await workspace.current?.format();
                        setFormatted(true);
                      } catch (error) {
                        setError(String(error));
                      }
                    }}
                    {...style("select-none text-button")}
                  >
                    <span
                      aria-hidden="true"
                      {...style(
                        "icon-inline",
                        formatted
                          ? "icon-lucide--check text-success"
                          : "icon-lucide--wand-sparkles",
                      )}
                    />
                    <span>{formatted ? "Formatted" : "Format"}</span>
                  </button>
                  <button
                    type="button"
                    title="Apply Stillwind lint fixes to this file"
                    disabled={!fixable}
                    onClick={async () => {
                      try {
                        await workspace.current?.fix(active);
                      } catch (error) {
                        setError(String(error));
                      }
                    }}
                    {...style("select-none text-button")}
                  >
                    <span aria-hidden="true" {...style("icon-inline icon-lucide--wrench")} />
                    <span>Fix</span>
                  </button>
                </div>
              </div>
              {error && view === "code" && (
                <div
                  role="alert"
                  {...style(
                    "flex overflow-auto px-3 py-2 max-block-32 shrink-0 items-start gap-2 text-caption text-foreground bg-danger/10 border-danger/40 border-be inline:hidden",
                  )}
                >
                  <span
                    aria-hidden="true"
                    {...style("icon-control icon-lucide--circle-x mbs-px shrink-0 text-danger")}
                  />
                  <pre
                    {...style("min-inline-0 flex-1 wrap-anywhere whitespace-pre-wrap code-font")}
                  >
                    {error}
                  </pre>
                  <button
                    type="button"
                    aria-label="Dismiss error"
                    title="Dismiss"
                    onClick={() => setError(undefined)}
                    {...style("shrink-0 icon-button")}
                  >
                    <span aria-hidden="true" {...style("icon-inline icon-lucide--x")} />
                  </button>
                </div>
              )}
              <div
                aria-label="File path"
                {...style(
                  "flex px-3 block-6 shrink-0 items-center gap-0.5 text-caption text-muted select-none",
                )}
              >
                {segments.map((segment, index) => (
                  <span key={index} {...style("flex items-center gap-1")}>
                    {index > 0 && (
                      <span
                        aria-hidden="true"
                        {...style("icon-inline icon-lucide--chevron-right text-subtle")}
                      />
                    )}
                    {index === segments.length - 1 && (
                      <span
                        aria-hidden="true"
                        data-type={getFileInfo(segment).type}
                        {...style(fileIcon, "icon-control shrink-0")}
                      />
                    )}
                    <span {...style(index === segments.length - 1 && "text-foreground")}>
                      {segment}
                    </span>
                  </span>
                ))}
              </div>
              <div {...style("relative min-block-0 flex-1")}>
                {!start && (
                  <div
                    {...style(
                      "absolute inset-0 grid place-items-center text-caption text-muted pointer-events-none",
                    )}
                  >
                    <span {...style("flex items-center gap-2")}>
                      <span
                        aria-hidden="true"
                        {...style(
                          "icon-inline icon-lucide--loader-circle text-accent animate-spin",
                        )}
                      />
                      Loading editor…
                    </span>
                  </div>
                )}
                <div ref={editor} {...style("block-full inline-full")} />
              </div>
            </section>
            <div
              {...style({
                "": "relative grid min-block-0 min-inline-0 border-divider border-s",
                "max-workbench:": "border-s-0 border-bs",
                "max-inline:": ["border-bs-0", view !== "preview" && "hidden"],
              })}
            >
              <Sash
                label="Resize result pane"
                orientation="vertical"
                value={results}
                min={320}
                max={1200}
                direction={-1}
                onChange={setResults}
                onReset={() => setResults(defaultResults())}
              />
              <ResultPane
                tab={tab}
                onTab={setTab}
                viewport={viewport}
                onViewport={setViewport}
                frame={frame}
                outputHost={outputHost}
                output={output}
                previewReady={outputReady && result != null}
                error={error}
                onDismissError={() => setError(undefined)}
              />
            </div>
          </div>
          <div
            {...style(
              "relative grid min-block-0",
              view !== "problems" && view !== "output" && "max-inline:hidden",
            )}
          >
            {!panelCollapsed && (
              <Sash
                label="Resize panel"
                orientation="horizontal"
                value={panel}
                min={96}
                max={600}
                direction={-1}
                onChange={setPanel}
                onReset={() => setPanel(defaultPanel)}
              />
            )}
            <Panel
              tab={panelTab}
              onTab={setPanelTab}
              problems={problems}
              onSelect={select}
              channels={channels}
              channel={channel}
              onChannel={setChannel}
              outputHost={channelHost}
              collapsed={panelCollapsed}
              onToggleCollapse={() => setPanelCollapsed((value) => !value)}
            />
          </div>
        </div>
      </div>
      {/* Four views do not fit the narrowest phones, so the bar scrolls horizontally. */}
      <nav
        ref={viewNav}
        aria-label="Views"
        {...style(
          "flex overflow-x-auto block-12 bg-background border-divider border-bs scrollbar-none inline:hidden",
        )}
      >
        {(["code", "preview", "problems", "output"] as const).map((id) => (
          <button
            key={id}
            type="button"
            aria-pressed={view === id}
            onClick={() => {
              setView(id);
              if (id === "problems" || id === "output") {
                setPanelTab(id);
              }
              setFilesOpen(false);
            }}
            {...style({
              "": "relative flex px-3 min-inline-24 flex-1 items-center justify-center gap-1.5 text-caption text-muted whitespace-nowrap select-none",
              "aria-pressed:":
                "text-foreground before:absolute before:inset-x-6 before:inset-bs-0 before:block-0.5 before:bg-accent",
            })}
          >
            <span
              aria-hidden="true"
              {...style(
                "icon-control",
                {
                  code: "icon-lucide--code-xml",
                  preview: "icon-lucide--app-window",
                  problems: "icon-lucide--circle-alert",
                  output: "icon-lucide--logs",
                }[id],
              )}
            />
            {
              {
                code: "Code",
                preview: "Preview",
                problems: `Problems (${problems.length})`,
                output: "Output",
              }[id]
            }
          </button>
        ))}
      </nav>
      <footer
        {...style(
          "flex block-6 items-stretch text-caption text-muted bg-background border-divider border-bs select-none",
        )}
      >
        <span role="status" {...style("flex px-3 items-center gap-1.5")}>
          <span
            aria-hidden="true"
            {...style(
              "icon-inline",
              status === "Ready"
                ? "icon-lucide--check text-success"
                : status.endsWith("error")
                  ? "icon-lucide--circle-x text-danger"
                  : "icon-lucide--loader-circle text-accent animate-spin",
            )}
          />
          {status}
        </span>
        <button
          type="button"
          aria-label={`${errors} errors, ${warnings} warnings. Show problems.`}
          title="Show problems"
          onClick={() => {
            setPanelTab("problems");
            setPanelCollapsed(false);
            setView("problems");
            setFilesOpen(false);
          }}
          {...style(
            "flex px-2 items-center gap-1 cursor-pointer hover:text-foreground hover:bg-surface-muted",
          )}
        >
          <span aria-hidden="true" {...style("icon-inline icon-lucide--circle-x")} />
          {errors}
          <span aria-hidden="true" {...style("icon-inline icon-lucide--triangle-alert ms-1")} />
          {warnings}
        </button>
        <span role="status" aria-live="polite" {...style("sr-only")}>
          {shared ? "Link copied to clipboard" : formatted ? "Formatted" : ""}
        </span>
        <span {...style("flex ms-auto px-3 items-center max-inline:hidden")}>
          {getFileInfo(active).label}
        </span>
      </footer>
      <dialog
        ref={confirmDialog}
        aria-labelledby="confirm-preset-title"
        onCancel={(event) => {
          event.preventDefault();
          setPendingPreset(undefined);
        }}
        {...style(
          "m-auto p-4 inline-[min(24rem,calc(100%-2rem))] text-foreground bg-surface rounded-panel border border-border shadow-overlay backdrop:bg-foreground/30",
        )}
      >
        <h2 id="confirm-preset-title" {...style("text-small font-semibold")}>
          Discard your changes?
        </h2>
        <p {...style("mbs-2 text-ui text-muted")}>
          Opening {pendingPreset?.title} will discard your edits in the current workspace.
        </p>
        <div {...style("flex mbs-4 justify-end gap-2")}>
          <button
            type="button"
            onClick={() => setPendingPreset(undefined)}
            {...style(
              "px-3 py-1.5 text-ui text-muted bg-surface-muted rounded-control cursor-pointer hover:text-foreground",
            )}
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => {
              if (!pendingPreset) {
                return;
              }
              const id = pendingPreset.id;
              setPendingPreset(undefined);
              location.hash = `preset=${id}`;
              location.reload();
            }}
            {...style(
              "px-3 py-1.5 text-ui text-action-foreground bg-action rounded-control cursor-pointer hover:bg-action-hover",
            )}
          >
            Discard and open
          </button>
        </div>
      </dialog>
    </div>
  );
}
