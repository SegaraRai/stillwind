// The generated declaration of this virtual module omits `buildSlice`, although nimbus-docs
// exports it and its `NimbusHead.astro` imports it. The Astro content mapper type-checks the
// components of nimbus-docs with the site, so the missing export fails the site's type check.
declare module "virtual:nimbus/config" {
  /** The partial-build slice, or `null` in a full build and in dev. */
  export const buildSlice: { prefix?: string } | null;
}
