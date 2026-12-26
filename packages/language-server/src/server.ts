import {
  documentationUrl,
  type AnalysisWorkspaceService,
  type DiscoverWorkspace,
  type OpenAnalysisWorkspaces,
  type OpenWorkspaces,
  type WorkspaceEditorResult,
  type WorkspaceResult,
} from "@stillwind/analysis";
import {
  CodeActionKind,
  DiagnosticSeverity,
  DidChangeWatchedFilesNotification,
  FileChangeType,
  LSPErrorCodes,
  MessageType,
  ResponseError,
  ShowMessageNotification,
  TextDocuments,
  TextDocumentSyncKind,
  type CancellationToken,
  type CodeAction,
  type Connection,
  type Diagnostic,
  type DiagnosticServerCancellationData,
  type DocumentDiagnosticReport,
  type InitializeParams,
  type TextDocumentEdit,
} from "vscode-languageserver";
import { TextDocument } from "vscode-languageserver-textdocument";

import {
  editorCodeActionKinds,
  projectLabel,
  registerEditorFeatures,
  sourceActions,
  type EditorQuery,
} from "./editor.ts";

/** Supplies analysis services and delegates transport exit to the embedding application. */
export interface LanguageServerOptions {
  /**
   * Opens services at initialization and after saves, watched file changes, configuration changes,
   * or workspace folder changes. Previous services are closed first. Open buffers are replayed.
   */
  openWorkspaces: OpenWorkspaces;
  /**
   * Opens a configuration for an open document that no service analyzes. The server calls this once
   * for each document until services reopen. Supplying it advertises editor features before any
   * service exists. Omission leaves such documents without analysis. A client with pull diagnostics
   * decides which documents reach this call, because only a diagnostic request starts discovery.
   * Editors open documents in the background, and each configuration starts a process that runs
   * its code.
   */
  discoverWorkspace?: DiscoverWorkspace;
  /**
   * Converts a service identity to the URI of its configuration file, where the server publishes
   * that service's errors.
   *
   * @param id - Key from a workspace map or an error map.
   * @param folders - Current workspace directory URIs.
   * @returns The file URI, or undefined when the identity names no file. The server then only logs
   * the error and notifies the user. Omitting this option has the same effect.
   */
  configurationUri?(id: string, folders: readonly string[]): string | undefined;
  /**
   * Handles the LSP exit notification using the embedding's transport or process policy.
   *
   * @param shutdown - Whether shutdown or explicit disposal was requested before exit.
   */
  onExit?(shutdown: boolean): void;
}

/**
 * Registers synchronization, diagnostics, fixes, hover, completion, colors, and sorting.
 * Analysis uses captured buffers and suppresses obsolete results. Quick fixes require every edited
 * document to be open and to match the report's source fingerprint.
 *
 * A client that declares `textDocument.diagnostic` requests diagnostics for each document, and the
 * server reports only the findings located in that document. Other clients receive every open
 * document's findings through `textDocument/publishDiagnostics`.
 *
 * @param connection - Caller-owned connection. Call listen after registration and dispose the
 * transport when finished. Diagnostic locations must use original documents and UTF-16 positions.
 * @param options - Workspace factory and optional exit handler. This server owns the opened services.
 * @returns Cleanup for the analysis services. It does not dispose the connection or its transport.
 */
export function createLanguageServer(
  connection: Connection,
  options: LanguageServerOptions,
): {
  /**
   * Waits for document and workspace changes already queued by the server.
   *
   * @returns The current control queue's completion promise. Queued failures are logged.
   */
  ready(): Promise<void>;
  /**
   * Reopens workspace configuration and files, replays current buffers, and schedules analysis.
   *
   * @returns Completion of the queued reload. Reload failures are logged, and analysis runs separately.
   */
  reload(): Promise<void>;
  /**
   * Stops scheduling analysis, cancels publication, and closes services after queued control work.
   *
   * @returns The same cleanup promise on repeated calls.
   * @throws An AggregateError if any service fails to close.
   */
  dispose(): Promise<void>;
} {
  const documents = new TextDocuments(TextDocument);
  const workspaces = new Map<string, AnalysisWorkspaceService>();
  const errors = new Map<string, string>();
  const cache = new Map<string, WorkspaceResult[]>();
  const published = new Set<string>();
  /** Documents already passed to discovery, which keeps later analysis passes from searching again. */
  const discovered = new Set<string>();
  /** Identities whose current error the user has seen, which keeps each from notifying again. */
  const reported = new Set<string>();
  /** Last logged error message of each identity, which keeps an unchanged error from repeating. */
  const logged = new Map<string, string>();
  /** Editor query failures already logged since services opened, which keeps each from repeating. */
  const queryFailures = new Set<string>();

  let roots: string[] = [];
  let initializationOptions: unknown;
  let registryDirectives = false;
  let snippets = false;
  /** Whether the client requests diagnostics instead of receiving published ones. */
  let pull = false;
  /** Whether the client accepts `workspace/diagnostic/refresh`. */
  let pullRefresh = false;
  /** Control generation whose open documents were prepared together for pull diagnostics. */
  let prepared: number | undefined;
  /** Serializes pull diagnostics, because a worker analyzes one document at a time. */
  let pulls = Promise.resolve();
  /** Last report for each pulled document. Its identity lets the client keep unchanged results. */
  const pullReports = new Map<string, { id: string; text: string }>();
  let nextReport = 0;
  let generation = 0;
  let controls = Promise.resolve();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let shutdown = false;
  let foldersSupported = false;
  let dynamicWatch = false;
  let active: AbortController | undefined;
  let disposal: Promise<void> | undefined;

  /**
   * Invalidates current results and serializes a workspace or document mutation.
   * Callback failures are logged and absorbed so subsequent mutations can run.
   *
   * @param action - Mutation to execute after previous control work. Shutdown skips registration.
   */
  const control = (action: () => Promise<void>) => {
    if (shutdown) {
      return;
    }
    active?.abort();
    generation++;
    cache.clear();
    controls = controls.then(action).catch((error: unknown) => {
      connection.console.error(errorText(error));
    });
  };

  /**
   * Takes ownership of opened services and replays every open buffer into them.
   *
   * @param opened - Services and initialization errors from the workspace factory or discovery.
   * @returns Completion of buffer replay.
   * @throws If buffer replay fails.
   */
  const adopt = async (opened: OpenAnalysisWorkspaces) => {
    for (const [id, error] of opened.errors ?? []) {
      errors.set(id, error);
    }
    for (const [id, workspace] of opened.workspaces) {
      connection.console.info(`Opened the Stillwind workspace ${id}`);
      workspaces.set(id, workspace);
      for (const document of documents.all()) {
        await workspace.update(document.uri, document.getText(), document.version);
      }
    }
  };

  /**
   * Closes existing services, opens the current roots, replays every open buffer, and logs the
   * outcome.
   *
   * @param reason - Event that requires the services, logged at debug level.
   * @returns Completion of service replacement and buffer replay.
   * @throws If service closure, the workspace factory, or buffer replay fails.
   */
  const open = async (reason: string) => {
    connection.console.debug(`Opening Stillwind workspaces after ${reason}`);
    const start = performance.now();
    await Promise.all([...workspaces.values()].map((workspace) => workspace.close()));
    workspaces.clear();
    errors.clear();
    discovered.clear();
    queryFailures.clear();
    await adopt(
      await options.openWorkspaces({
        workspaceFolders: roots,
        initializationOptions,
      }),
    );
    const elapsed = Math.round(performance.now() - start);
    if (workspaces.size) {
      const count = `${workspaces.size} Stillwind workspace${workspaces.size === 1 ? "" : "s"}`;
      connection.console.info(`Opened ${count} in ${elapsed} ms`);
    } else if (!errors.size) {
      connection.console.info(
        [
          roots.length
            ? `No Stillwind configuration was found in ${roots.join(", ")}.`
            : "No workspace folder is open.",
          ...(options.discoverWorkspace
            ? ["A configuration in a subdirectory opens when a document in that directory opens."]
            : []),
        ].join(" "),
      );
    }
  };

  /**
   * Opens configurations for documents that the last analysis pass left without results.
   *
   * @param uris - Document URIs. A document closed in the meantime is skipped.
   * @returns Completion of discovery and buffer replay.
   * @throws If discovery or buffer replay fails.
   */
  const discover = async (uris: readonly string[]) => {
    for (const uri of uris) {
      if (!documents.get(uri)) {
        continue;
      }
      const opened = await options.discoverWorkspace?.(
        uri,
        {
          workspaceFolders: roots,
          initializationOptions,
        },
        new Set([...workspaces.keys(), ...errors.keys()]),
      );
      if (opened) {
        await adopt(opened);
      }
    }
  };

  /**
   * Converts one document's analysis results to diagnostics.
   *
   * @param uri - Analyzed document, which receives the note about an incomplete analysis.
   * @param results - Results of each project that analyzed the document.
   * @param add - Receives each diagnostic with the URI of its location.
   */
  const collect = (
    uri: string,
    results: readonly WorkspaceResult[],
    add: (uri: string, diagnostic: Diagnostic) => void,
  ) => {
    for (const entry of results) {
      // A project label distinguishes the results only when several projects analyze the file.
      const source =
        results.length > 1
          ? `stillwind (${projectLabel(entry.config, entry.project)})`
          : "stillwind";
      for (const report of entry.result.reports) {
        const location = report.primary.location;
        const href = documentationUrl(report.code);
        add(location.uri, {
          range: range(location),
          severity:
            report.severity === "error" ? DiagnosticSeverity.Error : DiagnosticSeverity.Warning,
          source,
          code: report.code,
          ...(href ? { codeDescription: { href } } : {}),
          message: [report.message, ...report.notes].join("\n"),
          relatedInformation: report.related.map((label) => ({
            location: {
              uri: label.location.uri,
              range: range(label.location),
            },
            message: label.message ?? report.message,
          })),
        });
      }
      if (entry.result.status === "incomplete") {
        const missing =
          entry.result.dependencies
            ?.filter(
              (dependency) =>
                dependency.status === "unresolved" || dependency.status === "unsupported",
            )
            .map(
              (dependency) =>
                `${dependency.status}: ${dependency.specifier} from ${dependency.importer}`,
            ) ?? [];
        add(uri, {
          range: range(),
          severity: entry.result.error ? DiagnosticSeverity.Error : DiagnosticSeverity.Information,
          source,
          code: entry.result.error ? "SW_HOST" : "SW_UNVERIFIED",
          message: [
            entry.result.error ?? "Stillwind analysis is incomplete",
            ...missing,
            ...(entry.result.unverified ?? []).map((item) => `${item.moduleId}: ${item.reason}`),
          ].join("\n"),
        });
      }
    }
  };

  /**
   * Converts workspace errors to diagnostics on their configuration files.
   *
   * @param add - Receives each diagnostic with the URI of its configuration file.
   */
  const collectErrors = (add: (uri: string, diagnostic: Diagnostic) => void) => {
    for (const [file, error] of errors) {
      const uri = options.configurationUri?.(file, roots);
      if (uri) {
        add(uri, {
          range: range(),
          severity: DiagnosticSeverity.Error,
          source: "stillwind",
          code: "SW_HOST",
          message: error,
        });
      }
    }
  };

  /**
   * Logs each new or changed workspace error and forgets errors that ended. The user receives one
   * notification for each identity until its error ends, because the message of a configuration
   * error can change with each edit of the configuration.
   */
  const notifyErrors = () => {
    for (const [file, error] of errors) {
      const message = `${file}: ${error}`;
      if (logged.get(file) !== message) {
        logged.set(file, message);
        connection.console.error(message);
      }
      if (!reported.has(file)) {
        reported.add(file);
        void connection.sendNotification(ShowMessageNotification.type, {
          type: MessageType.Error,
          message: `Stillwind: ${message}`,
        });
      }
    }
    for (const file of reported) {
      if (!errors.has(file)) {
        reported.delete(file);
        logged.delete(file);
      }
    }
  };

  /**
   * Sends deduplicated cached diagnostics and workspace errors, then records their document URIs.
   * Empty notifications clear diagnostics for previously published or currently open documents.
   */
  const publish = () => {
    const open = new Map(documents.all().map((document) => [uriKey(document.uri), document.uri]));
    const grouped = new Map<string, Diagnostic[]>();
    const seen = new Set<string>();
    /**
     * Appends a diagnostic only once for its document and complete serialized value.
     *
     * @param reported - Original document URI, in any spelling of that document.
     * @param diagnostic - Diagnostic with original LSP positions.
     */
    const add = (reported: string, diagnostic: Diagnostic) => {
      const uri = open.get(uriKey(reported)) ?? reported;
      const key = JSON.stringify([uri, diagnostic]);
      if (!seen.has(key)) {
        seen.add(key);
        const list = grouped.get(uri) ?? [];
        list.push(diagnostic);
        grouped.set(uri, list);
      }
    };
    for (const [uri, results] of cache) {
      collect(uri, results, add);
    }
    collectErrors(add);
    notifyErrors();
    // Clients treat spellings of one file as one resource, so a second notification for another
    // spelling would replace the first.
    const targets = new Map(
      [...published, ...grouped.keys(), ...open.values()].map((uri) => [uriKey(uri), uri]),
    );
    for (const uri of targets.values()) {
      const version = documents.get(uri)?.version;
      void connection.sendDiagnostics({
        uri,
        ...(version === undefined ? {} : { version }),
        diagnostics: grouped.get(uri) ?? [],
      });
    }
    published.clear();
    for (const uri of grouped.keys()) {
      published.add(uri);
    }
  };

  /**
   * Analyzes open buffers after queued mutations and publishes only a current, non-stale batch.
   * Service failures become workspace errors. An obsolete or cancelled batch leaves the cache unchanged.
   *
   * @param revision - Control generation captured when analysis was scheduled.
   * @returns Completion of the analysis pass or its early discard.
   */
  const analyze = async (revision: number) => {
    await controls;
    if (shutdown || revision !== generation) {
      return;
    }
    const cancellation = new AbortController();
    active = cancellation;
    const next = new Map<string, WorkspaceResult[]>();
    for (const [file, workspace] of workspaces) {
      try {
        await workspace.prepare?.(
          documents.all().map((document) => document.uri),
          cancellation.signal,
        );
      } catch (error) {
        errors.set(file, String(error));
      }
      if (revision !== generation || shutdown) {
        return;
      }
    }
    for (const document of documents.all()) {
      const results: WorkspaceResult[] = [];
      for (const [file, workspace] of workspaces) {
        try {
          results.push(...(await workspace.analyze(document.uri, cancellation.signal)));
          errors.delete(file);
        } catch (error) {
          errors.set(file, String(error));
        }
      }
      if (revision !== generation || shutdown) {
        return;
      }
      if (
        results.some(({ result }) => result.status === "stale" || result.status === "cancelled")
      ) {
        return;
      }
      next.set(document.uri, results);
    }
    if (revision === generation) {
      cache.clear();
      for (const [uri, result] of next) {
        cache.set(uri, result);
      }
      publish();
      discoverUncovered();
    }
  };

  /**
   * Starts discovery for documents that the last analysis pass left without results. Each document
   * is passed to discovery once until services reopen.
   */
  const discoverUncovered = () => {
    const uncovered = options.discoverWorkspace
      ? [...cache].flatMap(([uri, results]) => (results.length || discovered.has(uri) ? [] : [uri]))
      : [];
    if (uncovered.length) {
      for (const uri of uncovered) {
        discovered.add(uri);
      }
      control(() => discover(uncovered));
      schedule();
    }
  };

  /**
   * Replaces the pending 40 ms timer with an analysis pass for the current control generation. A
   * pull client instead receives a request to pull its documents again, without a pass here.
   */
  const schedule = () => {
    if (timer) {
      clearTimeout(timer);
    }
    if (pull) {
      timer = setTimeout(() => {
        notifyErrors();
        if (pullRefresh) {
          void connection.languages.diagnostics.refresh().catch((error: unknown) => {
            connection.console.error(errorText(error));
          });
        }
      }, 40);
      return;
    }
    const revision = generation;
    timer = setTimeout(() => {
      void analyze(revision).catch((error: unknown) => {
        connection.console.error(errorText(error));
      });
    }, 40);
  };

  /**
   * Analyzes one document for a pull request, and retries once after discovery opens a service.
   * Results stay cached until the next control generation. Open documents are prepared together
   * once per generation, because the checker then loads them in one batch.
   *
   * @param uri - Requested document URI.
   * @param token - Client cancellation.
   * @returns Results of each project, or an empty list for a closed document or after shutdown.
   * @throws A `ResponseError` with `RequestCancelled` after client cancellation, or with
   * `ServerCancelled` and `retriggerRequest` after a change makes the analysis obsolete.
   */
  const pullResults = async (uri: string, token: CancellationToken): Promise<WorkspaceResult[]> => {
    for (;;) {
      await controls;
      if (token.isCancellationRequested) {
        throw new ResponseError(LSPErrorCodes.RequestCancelled, "Diagnostics request cancelled");
      }
      if (shutdown || !documents.get(uri)) {
        return [];
      }
      const cached = cache.get(uri);
      if (cached) {
        return cached;
      }
      const revision = generation;
      const cancellation = new AbortController();
      active = cancellation;
      const subscription = token.onCancellationRequested(() => cancellation.abort());
      const results: WorkspaceResult[] = [];
      try {
        for (const [file, workspace] of workspaces) {
          try {
            if (prepared !== revision) {
              await workspace.prepare?.(
                documents.all().map((document) => document.uri),
                cancellation.signal,
              );
            }
            results.push(...(await workspace.analyze(uri, cancellation.signal)));
            errors.delete(file);
          } catch (error) {
            errors.set(file, String(error));
          }
        }
      } finally {
        subscription.dispose();
      }
      if (shutdown) {
        return [];
      }
      if (token.isCancellationRequested) {
        throw new ResponseError(LSPErrorCodes.RequestCancelled, "Diagnostics request cancelled");
      }
      if (
        revision !== generation ||
        results.some(({ result }) => result.status === "stale" || result.status === "cancelled")
      ) {
        throw new ResponseError<DiagnosticServerCancellationData>(
          LSPErrorCodes.ServerCancelled,
          "Stillwind analysis became obsolete",
          { retriggerRequest: true },
        );
      }
      prepared = revision;
      cache.set(uri, results);
      if (results.length || discovered.has(uri) || !options.discoverWorkspace) {
        return results;
      }
      discovered.add(uri);
      control(() => discover([uri]));
    }
  };

  /**
   * Answers a pull request with the findings located in one document and in its configuration
   * errors. Findings in other documents appear when the client pulls those documents.
   *
   * @param uri - Requested document URI.
   * @param previous - Report identity that the client retains.
   * @param token - Client cancellation.
   * @returns An unchanged report when the content matches the retained report, otherwise a full one.
   * @throws The errors of `pullResults`.
   */
  const pullDiagnostics = async (
    uri: string,
    previous: string | undefined,
    token: CancellationToken,
  ): Promise<DocumentDiagnosticReport> => {
    const results = await pullResults(uri, token);
    const key = uriKey(uri);
    const items = new Map<string, Diagnostic>();
    /**
     * Keeps a diagnostic only when it belongs to the requested document.
     *
     * @param location - URI of the diagnostic, in any spelling.
     * @param diagnostic - Diagnostic with original LSP positions.
     */
    const add = (location: string, diagnostic: Diagnostic) => {
      if (uriKey(location) === key) {
        items.set(JSON.stringify(diagnostic), diagnostic);
      }
    };
    collect(uri, results, add);
    collectErrors(add);
    notifyErrors();
    const text = [...items.keys()].join("\n");
    let report = pullReports.get(uri);
    if (report?.text !== text) {
      report = { id: String(++nextReport), text };
      pullReports.set(uri, report);
    }
    return previous === report.id
      ? { kind: "unchanged", resultId: report.id }
      : { kind: "full", resultId: report.id, items: [...items.values()] };
  };

  /**
   * Queries services after queued mutations and checks document versions and source fingerprints.
   * Each distinct query failure is logged once until services reopen. The cancellation subscription
   * is released after the request.
   *
   * @param uri - URI of the open original document.
   * @param request - Editor operation expressed in that document's UTF-16 coordinates.
   * @param token - LSP cancellation forwarded through an AbortSignal.
   * @returns Current project results, or an empty list after changes, cancellation, or failure.
   */
  const query: EditorQuery = async (uri, request, token: CancellationToken) => {
    await controls;
    if (request.kind === "completion" || request.kind === "resolve") {
      request = {
        ...request,
        registryDirectives,
        snippets,
      };
    }
    const document = documents.get(uri);
    if (!document || shutdown || token.isCancellationRequested) {
      return [];
    }
    const version = document.version;
    const revision = generation;
    const controller = new AbortController();
    const subscription = token.onCancellationRequested(() => controller.abort());
    const results: WorkspaceEditorResult[] = [];
    try {
      for (const workspace of workspaces.values()) {
        if (workspace.query) {
          results.push(...(await workspace.query(uri, request, controller.signal)));
        }
      }
      if (
        token.isCancellationRequested ||
        revision !== generation ||
        documents.get(uri)?.version !== version
      ) {
        return [];
      }
      const { fingerprint } = await import("@stillwind/native");
      return results.filter((entry) => entry.result.revision === fingerprint(document.getText()));
    } catch (error) {
      const message = errorText(error);
      if (!queryFailures.has(message)) {
        queryFailures.add(message);
        connection.console.error(message);
      }
      return [];
    } finally {
      subscription.dispose();
    }
  };
  registerEditorFeatures(connection, documents, query);

  connection.onInitialize(async (params: InitializeParams) => {
    initializationOptions = params.initializationOptions;
    registryDirectives = completionRegistrySetting(initializationOptions) ?? false;
    pull = params.capabilities.textDocument?.diagnostic !== undefined;
    pullRefresh = params.capabilities.workspace?.diagnostics?.refreshSupport === true;
    snippets =
      params.capabilities.textDocument?.completion?.completionItem?.snippetSupport === true;
    foldersSupported = params.capabilities.workspace?.workspaceFolders === true;
    dynamicWatch =
      params.capabilities.workspace?.didChangeWatchedFiles?.dynamicRegistration === true;
    roots =
      params.workspaceFolders?.map((folder) => folder.uri) ??
      (params.rootUri ? [params.rootUri] : []);
    await open("initialization");
    const editor =
      options.discoverWorkspace != null ||
      [...workspaces.values()].some((workspace) => workspace.query != null);
    return {
      capabilities: {
        textDocumentSync: TextDocumentSyncKind.Incremental,
        codeActionProvider: {
          codeActionKinds: [CodeActionKind.QuickFix, ...(editor ? editorCodeActionKinds : [])],
        },
        ...(pull
          ? {
              diagnosticProvider: {
                identifier: "stillwind",
                interFileDependencies: true,
                workspaceDiagnostics: false,
              },
            }
          : {}),
        hoverProvider: editor,
        definitionProvider: editor,
        ...(editor
          ? {
              completionProvider: {
                resolveProvider: true,
                triggerCharacters: ["@", ":", "-", "/", "[", "(", " "],
              },
              documentLinkProvider: {
                resolveProvider: false,
              },
            }
          : {}),
        colorProvider: editor,
        workspace: {
          workspaceFolders: {
            supported: true,
            changeNotifications: true,
          },
        },
      },
      serverInfo: {
        name: "Stillwind",
      },
    };
  });
  connection.onInitialized(async () => {
    if (foldersSupported) {
      connection.workspace.onDidChangeWorkspaceFolders(({ added, removed }) => {
        const deleted = new Set(removed.map((folder) => folder.uri));
        roots = [
          ...roots.filter((root) => !deleted.has(root)),
          ...added.map((folder) => folder.uri),
        ];
        control(() => open("a workspace folder change"));
        schedule();
      });
    }
    if (dynamicWatch) {
      await connection.client.register(DidChangeWatchedFilesNotification.type, {
        watchers: [
          {
            globPattern: "**/*",
          },
        ],
      });
    }
    schedule();
  });
  documents.onDidChangeContent(({ document }) => {
    control(async () => {
      if (documents.get(document.uri)?.version !== document.version) {
        return;
      }
      for (const workspace of workspaces.values()) {
        await workspace.update(document.uri, document.getText(), document.version);
      }
    });
    if (!pull) {
      schedule();
    }
  });
  documents.onDidClose(({ document }) => {
    pullReports.delete(document.uri);
    control(async () => {
      for (const workspace of workspaces.values()) {
        await workspace.closeDocument(document.uri);
      }
    });
    schedule();
  });
  /**
   * Reopens the workspaces if any service cannot reuse its current buffers after a save or file
   * change. Without services, reopening lets a new or corrected configuration take effect.
   *
   * @param uris - Document URIs from the save or watch notification. The list must not be empty.
   * @param event - Notification kind for the log, such as `save`.
   * @param existing - The URIs of `uris` whose files existed before the change.
   * @returns Completion of the checks and any required workspace replacement.
   * @throws If a service check or workspace replacement fails.
   */
  const refresh = async (uris: readonly string[], event: string, existing?: readonly string[]) => {
    const others = uris.length > 1 ? ` and ${uris.length - 1} other files` : "";
    const reason = `the ${event} of ${uris[0]}${others}`;
    if (!workspaces.size || (errors.size && uris.some(isConfigurationUri))) {
      await open(reason);
      return;
    }
    for (const workspace of workspaces.values()) {
      if (!(await workspace.refresh?.(uris, existing))) {
        await open(reason);
        break;
      }
    }
  };
  documents.onDidSave(({ document }) => {
    control(() => refresh([document.uri], "save"));
    schedule();
  });
  /**
   * Decides whether watched changes need work. Starting that work cancels running analysis, so
   * changes to unrelated files must not reach it.
   *
   * @param uris - Document URIs from the watch notification.
   * @param existing - The URIs of `uris` whose files existed before the change.
   * @returns True for a configuration file while a service is missing or failed, and when a service
   * reports that the changes affect it. A service without an `affects` check counts as affected.
   * @throws If a service check fails.
   */
  const affected = async (uris: readonly string[], existing: readonly string[]) => {
    if ((!workspaces.size || errors.size) && uris.some(isConfigurationUri)) {
      return true;
    }
    for (const workspace of workspaces.values()) {
      if ((await workspace.affects?.(uris, existing)) ?? true) {
        return true;
      }
    }
    return false;
  };
  connection.onDidChangeWatchedFiles(({ changes }) => {
    const uris = changes.map((change) => change.uri);
    const existing = changes
      .filter((change) => change.type === FileChangeType.Changed)
      .map((change) => change.uri);
    void affected(uris, existing)
      .then((result) => {
        if (result) {
          control(() => refresh(uris, "change", existing));
          schedule();
        }
      })
      .catch((error: unknown) => {
        connection.console.error(errorText(error));
      });
  });
  connection.languages.diagnostics.on((params, token) => {
    const task = pulls.then(() =>
      pullDiagnostics(params.textDocument.uri, params.previousResultId, token),
    );
    pulls = task.then(
      () => undefined,
      () => undefined,
    );
    return task;
  });
  connection.onDidChangeConfiguration(({ settings }) => {
    control(async () => {
      registryDirectives =
        completionRegistrySetting(settings?.stillwind ?? settings) ?? registryDirectives;
      await open("a configuration change");
    });
    schedule();
  });
  connection.onCodeAction(async (params, token) => {
    const document = documents.get(params.textDocument.uri);
    const result: CodeAction[] = document
      ? await sourceActions(document, params.context.only, token, query)
      : [];
    if (
      params.context.only &&
      !params.context.only.some(
        (kind) =>
          CodeActionKind.QuickFix === kind || CodeActionKind.QuickFix.startsWith(`${kind}.`),
      )
    ) {
      return result;
    }
    if (token.isCancellationRequested) {
      return result;
    }
    const { fingerprint } = await import("@stillwind/native");
    if (token.isCancellationRequested) {
      return result;
    }
    for (const entries of cache.values()) {
      for (const entry of entries) {
        for (const report of entry.result.reports) {
          const primary = report.primary.location;
          if (
            uriKey(primary.uri) !== uriKey(params.textDocument.uri) ||
            primary.endLine < params.range.start.line ||
            primary.startLine > params.range.end.line
          ) {
            continue;
          }
          if (
            document &&
            (primary.endUtf16 < document.offsetAt(params.range.start) ||
              primary.startUtf16 > document.offsetAt(params.range.end))
          ) {
            continue;
          }
          const reportRange = range(primary);
          // Linking the client's diagnostics lets the editor offer these fixes from the lightbulb
          // and from the Problems panel.
          const diagnostics = params.context.diagnostics.filter(
            (diagnostic) =>
              diagnostic.code === report.code &&
              JSON.stringify(diagnostic.range) === JSON.stringify(reportRange),
          );
          for (const [index, action] of report.actions.entries()) {
            const changes = new Map<string, TextDocumentEdit>();
            let valid = true;
            for (const edit of action.edits) {
              const key = uriKey(edit.location.uri);
              const document = documents.all().find(({ uri }) => uriKey(uri) === key);
              if (!document || fingerprint(document.getText()) !== edit.location.revision) {
                valid = false;
                break;
              }
              const change = changes.get(document.uri) ?? {
                textDocument: {
                  uri: document.uri,
                  version: document.version,
                },
                edits: [],
              };
              change.edits.push({
                range: range(edit.location),
                newText: edit.replacement,
              });
              changes.set(document.uri, change);
            }
            if (valid && changes.size) {
              result.push({
                title: action.title,
                kind: CodeActionKind.QuickFix,
                ...(diagnostics.length ? { diagnostics } : {}),
                // The first fix that edits only the reported document is the one that
                // `stillwind lint --fix` applies.
                ...(index === 0 &&
                action.edits.every(
                  (edit) =>
                    edit.location.uri === primary.uri &&
                    edit.location.revision === primary.revision,
                )
                  ? { isPreferred: true }
                  : {}),
                edit: {
                  documentChanges: [...changes.values()],
                },
              });
            }
          }
        }
      }
    }
    return result.filter(
      (action, index) =>
        result.findIndex((candidate) => JSON.stringify(candidate) === JSON.stringify(action)) ===
        index,
    );
  });
  /**
   * Stops publication and closes all services after the control queue settles.
   *
   * @returns A shared cleanup promise, including on repeated calls.
   * @throws An AggregateError containing every service closure failure.
   */
  const dispose = (): Promise<void> => {
    disposal ??= (async () => {
      shutdown = true;
      active?.abort();
      generation++;
      cache.clear();
      if (timer) {
        clearTimeout(timer);
      }
      await controls;
      const closed = await Promise.allSettled(
        [...workspaces.values()].map((workspace) => workspace.close()),
      );
      workspaces.clear();
      const failed = closed.filter((result) => result.status === "rejected");
      if (failed.length) {
        throw new AggregateError(
          failed.map((result) => result.reason),
          "Failed to close language server analysis services",
        );
      }
    })();
    return disposal;
  };
  connection.onShutdown(dispose);
  connection.onExit(() => {
    options.onExit?.(shutdown);
  });
  documents.listen(connection);
  return {
    ready: () => controls,
    reload: async () => {
      control(() => open("a reload request"));
      schedule();
      await controls;
    },
    dispose,
  };
}

/**
 * Creates a comparison key for spellings of one file URI. Editors and Node encode characters and
 * spell Windows drive letters differently, for example `file:///f%3A/a` and `file:///F:/a`.
 *
 * @param uri - Document URI. Do not send the result to a client.
 * @returns The decoded URI with a lowercase drive letter, or the input if it cannot be decoded.
 */
export function uriKey(uri: string): string {
  try {
    uri = decodeURIComponent(uri);
  } catch {
    return uri;
  }
  return uri.replace(/^file:\/\/\/[a-z]:/i, (drive) => drive.toLowerCase());
}

/**
 * Formats an unexpected failure for the log.
 *
 * @param error - Thrown value.
 * @returns The stack trace of an `Error`, which includes its message, or the string form of other
 * values.
 */
function errorText(error: unknown): string {
  return error instanceof Error && error.stack ? error.stack : String(error);
}

/**
 * Recognizes a Stillwind configuration file by name.
 *
 * @param uri - Document URI.
 * @returns Whether the file name is `stillwind.config` with any extension.
 */
function isConfigurationUri(uri: string): boolean {
  return /\/stillwind\.config\.[^/]+$/.test(uri);
}

/**
 * Reads the editor-only completion field from initialization options or configuration settings.
 *
 * @param value - A protocol object that may contain `completion.registryDirectives`.
 * @returns The boolean setting, or undefined when the field is absent or invalid.
 */
function completionRegistrySetting(value: unknown): boolean | undefined {
  if (!value || typeof value !== "object") {
    return undefined;
  }
  const completion = (value as Record<string, unknown>).completion;
  if (!completion || typeof completion !== "object") {
    return undefined;
  }
  const registry = (completion as Record<string, unknown>).registryDirectives;
  return typeof registry === "boolean" ? registry : undefined;
}

/**
 * Copies a native diagnostic location into LSP positions.
 *
 * @param location - Original document positions with zero-based lines and UTF-16 columns.
 * @returns The half-open range, or an empty range at document start when no location is supplied.
 */
function range(location?: {
  /** Zero-based line containing the inclusive start. */
  startLine: number;
  /** UTF-16 column of the inclusive start. */
  startColumn: number;
  /** Zero-based line containing the exclusive end. */
  endLine: number;
  /** UTF-16 column of the exclusive end. */
  endColumn: number;
}) {
  return {
    start: {
      line: location?.startLine ?? 0,
      character: location?.startColumn ?? 0,
    },
    end: {
      line: location?.endLine ?? 0,
      character: location?.endColumn ?? 0,
    },
  };
}
