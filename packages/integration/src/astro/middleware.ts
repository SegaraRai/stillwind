/// <reference types="astro/client" />

import { defineMiddleware } from "astro:middleware";
import { getStyles } from "virtual:stillwind/astro-styles";

import { insertStyles } from "./document.ts";

/**
 * Bodies of responses that already contain Stillwind styles. `Astro.rewrite()` runs the middleware
 * again for the target route inside the original request. The inner run inserts the styles of the
 * target route, and the outer run, whose context still names the original route, must not insert
 * the styles of the original route into the same document.
 */
const styledBodies = new WeakSet<ReadableStream<Uint8Array>>();

export const onRequest = defineMiddleware(async (context, next) => {
  const response = await next();
  if (
    !response.body ||
    styledBodies.has(response.body) ||
    !response.headers.get("content-type")?.startsWith("text/html")
  ) {
    return response;
  }
  const styles = await getStyles(context.routePattern);
  if (!styles) {
    return response;
  }
  const styled = insertStyles(response, styles);
  if (styled.body) {
    styledBodies.add(styled.body);
  }
  return styled;
});
