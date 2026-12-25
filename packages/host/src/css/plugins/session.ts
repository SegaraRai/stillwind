import { NativeDesignSystemLoader, type NativeProjectSession } from "@stillwind/native";

import { tracePhase } from "../../compilation/trace.ts";
import type { PluginRuntime } from "./runtime.ts";

/**
 * A session's plugin runtime and the definition generation that its design system contains.
 */
interface SessionPlugins {
  /** Runtime of the CSS graph that the session was created or reloaded from. */
  runtime: PluginRuntime;
  /** Value of {@link PluginRuntime.generation} that the session's design system contains. */
  generation: number;
  /** Loader of the session's design system after the last reload with definitions. */
  loader?: NativeDesignSystemLoader;
}

/** Runtimes of sessions whose design systems load plugins with dynamic families. */
const sessions = new WeakMap<NativeProjectSession, SessionPlugins>();

/**
 * Associates a session with the plugin runtime of the CSS graph that it was created or reloaded
 * from, so that compilation can define dynamic candidates.
 *
 * @param session - Native session.
 * @param runtime - Runtime returned with the graph, or undefined to detach.
 * @param generation - Definition generation of the loader that the session uses. Defaults to
 * zero, the generation of the graph's original loader.
 */
export function attachPlugins(
  session: NativeProjectSession,
  runtime?: PluginRuntime,
  generation = 0,
): void {
  if (runtime?.dynamic) {
    sessions.set(session, {
      runtime,
      generation,
    });
  } else {
    sessions.delete(session);
  }
}

/**
 * Compiles with the definitions of the attached plugins, and defines the dynamic candidates that
 * the compilation reports.
 *
 * A session whose design system lacks definitions that the runtime added later is reloaded
 * first. After each compilation, new candidates go to the plugins, and when they return CSS the
 * session is reloaded and `compile` runs again, at most `rounds` more times. A session without
 * plugins runs `compile` once.
 *
 * @param session - Native session whose output `compile` returns.
 * @param compile - Compiles the graph into the session and returns its module outputs.
 * @param rounds - Most reloads after the first compilation.
 * @returns The output of the last compilation.
 * @throws If a plugin, a reload, or `compile` fails.
 */
export async function compileWithPlugins<
  Output extends {
    modules: readonly {
      dynamicCandidates: readonly string[];
    }[];
  },
>(session: NativeProjectSession, compile: () => Output, rounds: number): Promise<Output> {
  const binding = sessions.get(session);
  if (!binding) {
    return compile();
  }
  syncSessionPlugins(session);
  let output = compile();
  for (let round = 0; round < rounds; round++) {
    const candidates = output.modules.flatMap((module) => module.dynamicCandidates);
    const changed = await binding.runtime.resolve(candidates);
    // Another compilation can have resolved the same candidates while this one waited, and its
    // definitions are then missing from `output` although this call added none.
    if (!changed && binding.generation >= binding.runtime.generation) {
      break;
    }
    syncSessionPlugins(session);
    output = compile();
  }
  return output;
}

/**
 * Returns the loader whose design system a session uses after plugin definitions were added.
 *
 * @param session - Native session.
 * @returns The loader of the last reload with definitions, or undefined when the session still
 * uses the loader that it was created or attached with.
 */
export function pluginLoader(session: NativeProjectSession): NativeDesignSystemLoader | undefined {
  return sessions.get(session)?.loader;
}

/**
 * Defines the plugin candidates of several sources before individual modules are compiled.
 *
 * @param session - Session attached to the project's plugin runtime.
 * @param loader - Initial loader of the same session.
 * @param candidates - Candidates and variant prefixes that the scans of the sources found, as
 * `NativeModuleSummary.candidates` lists them.
 * @returns Completion of candidate resolution and any required CSS reload, without publishing modules.
 * @throws If a plugin or CSS reload fails. Individual compilations can continue with the same
 * runtime, because they request the candidates that failed again. After a failed reload, they
 * request every candidate of this call again, except the candidates of Tailwind plugins.
 */
export async function prepareSourcePlugins(
  session: NativeProjectSession,
  loader: NativeDesignSystemLoader,
  candidates: readonly string[],
): Promise<void> {
  const binding = sessions.get(session);
  if (!binding) {
    return;
  }
  const query = (binding.loader ?? loader).editorQuery();
  const dynamic = candidates.length
    ? query.dynamicCandidates([...new Set(candidates)].join(" "))
    : [];
  let failure: { error: unknown } | undefined;
  if (dynamic.length) {
    try {
      await binding.runtime.resolve(dynamic);
    } catch (error) {
      failure = {
        error,
      };
    }
  }
  try {
    syncSessionPlugins(session);
  } catch (error) {
    binding.runtime.forget(dynamic);
    throw error;
  }
  if (failure) {
    throw failure.error;
  }
}

/**
 * Reloads `session` when its attached plugin runtime has definitions from a newer generation, such
 * as definitions that a deferred {@link PluginRuntime.initialize} left unreplayed.
 *
 * @param session - Native session to synchronize. A session without attached plugins stays unchanged.
 * @throws If the native session rejects the replayed CSS.
 */
export function syncSessionPlugins(session: NativeProjectSession): void {
  const binding = sessions.get(session);
  if (!binding || binding.generation >= binding.runtime.generation) {
    return;
  }
  tracePhase("plugin-reload", 1, () => {
    const replayed = binding.runtime.replay(session, true);
    session.reload(replayed);
    binding.generation = binding.runtime.generation;
    binding.loader = replayed;
  });
}
