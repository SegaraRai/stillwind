declare module "virtual:stillwind/astro-styles" {
  /**
   * Reads markup for the active SSR environment's document stylesheet.
   *
   * @param route - Route pattern of the request, as `context.routePattern` names it.
   * @returns Inline styles and an HMR script in development. In production, the stylesheet links
   * that the route needs, or links for every part when the route is unknown.
   * @throws If the development project is unavailable or stylesheet planning fails.
   */
  export function getStyles(route: string): Promise<string>;
}
