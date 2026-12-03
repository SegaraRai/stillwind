import type { Browser, Page } from "playwright";
import { expect } from "vite-plus/test";

import type { FixtureApplication } from "./application.ts";
import { expectCss } from "./browser.ts";
import type { Fixture } from "./fixture.ts";

type SplitRoute = NonNullable<Fixture["splitRoute"]>;

/**
 * Creates the production contracts for split CSS delivery across two routes.
 * Each contract opens its own page.
 */
export function splitContracts(app: FixtureApplication, route: SplitRoute) {
  const fixture = app.fixture;
  return {
    /**
     * Server HTML for the main page omits the generated rules of the second route, which the
     * route's own server HTML applies. Rules with the route's expected declarations count as the
     * route's rules under any class name. The route's server HTML also links the rules of the
     * element that only the browser renders, before any script runs.
     */
    serverSelection: async () => {
      const page = await app.open(false);
      await app.navigate(page, route.path);
      await expectCss(page, route.target, route.css);
      if (route.clientOnly) {
        expect(
          await routeRules(page, [], route.clientOnly.css),
          "The route's server HTML needs the rules of its client-only element",
        ).not.toEqual([]);
      }
      const classes = await page
        .locator(route.target)
        .evaluate((element) => [...element.classList].filter((name) => name.startsWith("sw_")));
      expect(classes.length, "The split route target needs a generated class").toBeGreaterThan(0);
      await app.navigateHome(page);
      await expectCss(page, fixture.page.target, fixture.page.css);
      expect(await routeRules(page, classes, route.css)).toEqual([]);
    },
    /**
     * The document keeps one stylesheet link per split occurrence, in manifest order, after
     * hydration and after client navigation to the second route.
     */
    links: async () => {
      const page = await app.open();
      await page.locator(fixture.page.ready).waitFor();
      await expect.poll(() => linkProblems(page)).toEqual([]);
      await page.locator(route.link).click();
      await expectCss(page, route.target, route.css);
      if (route.clientOnly) {
        await expectCss(page, route.clientOnly.target, route.clientOnly.css);
      }
      await expect.poll(() => linkProblems(page)).toEqual([]);
    },
  };
}

/**
 * Checks the stylesheet selection of server HTML for a production build with split emission, with
 * scripts disabled: the main page omits the rules of a second route, and the second route applies
 * them.
 *
 * @param browser - Browser that opens a new context without JavaScript.
 * @param home - URL of the main page.
 * @param route - URL of the second route.
 * @param target - Selector of an element on the second route.
 * @param css - Computed values that the element receives only from rules of the second route.
 */
export async function expectSplitServerSelection(
  browser: Browser,
  home: string,
  route: string,
  target: string,
  css: Record<string, string>,
): Promise<void> {
  const context = await browser.newContext({ javaScriptEnabled: false });
  try {
    const page = await context.newPage();
    await page.goto(home);
    expect(await routeRules(page, [], css), "Main page server HTML has second route rules").toEqual(
      [],
    );
    await page.goto(route);
    await expectCss(page, target, css);
  } finally {
    await context.close();
  }
}

/**
 * Lists the selectors of the document's style rules that serve the second route: rules that use
 * one of its generated class names, and rules that declare all of its expected CSS values.
 * The second form also finds copies of the route's rules under other class names.
 */
async function routeRules(
  page: Page,
  classes: string[],
  css: Record<string, string>,
): Promise<string[]> {
  return page.evaluate(
    ({ classes, css }) => {
      const selectors: string[] = [];
      const declarations = Object.entries(css).map(([property, value]) => [
        property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`),
        value,
      ]);
      const visit = (rules: CSSRuleList) => {
        for (const rule of rules) {
          if (
            rule instanceof CSSStyleRule &&
            (classes.some((name) => new RegExp(`\\.${name}(?![\\w-])`).test(rule.selectorText)) ||
              declarations.every(
                ([property, value]) => rule.style.getPropertyValue(property) === value,
              ))
          ) {
            selectors.push(rule.selectorText);
          }
          if ("cssRules" in rule) {
            visit(rule.cssRules as CSSRuleList);
          }
        }
      };
      for (const sheet of document.styleSheets) {
        visit(sheet.cssRules);
      }
      return selectors;
    },
    { classes, css },
  );
}

/**
 * Describes stylesheet links that load the same split occurrence twice or out of manifest order.
 *
 * Tagged links carry `data-stillwind-part` and `data-stillwind-order`. A repeated occurrence may
 * share its URL with another tagged link, but an untagged link must not share the URL of any other
 * link.
 */
export async function linkProblems(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const problems: string[] = [];
    const links = [...document.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')];
    const tagged = links.filter((link) => link.dataset.stillwindPart !== undefined);
    const parts = tagged.map((link) => link.dataset.stillwindPart);
    if (new Set(parts).size !== parts.length) {
      problems.push(`repeated occurrences: ${parts.join(", ")}`);
    }
    const orders = tagged.map((link) => Number(link.dataset.stillwindOrder));
    if (orders.some((order, index) => index > 0 && order < orders[index - 1])) {
      problems.push(`occurrences out of order: ${orders.join(", ")}`);
    }
    for (const link of links) {
      if (
        link.dataset.stillwindPart === undefined &&
        links.some((other) => other !== link && other.href === link.href)
      ) {
        problems.push(`duplicate link: ${link.href}`);
      }
    }
    return [...new Set(problems)];
  });
}
