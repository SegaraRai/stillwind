---
"stillwind": minor
---

Development builds now record where each `style()` call is written, as `path:line:column`, so you can find the call from browser developer tools. Each rule that the call generates declares the location first in the `--sw-source` custom property, which the stylesheet registers with `inherits: false`, and the props that the call returns carry it in the `data-stillwind-source` attribute. Rename either one with the `sourceLocations.property` and `sourceLocations.attribute` configuration fields, set a field to `false` to remove it, or set `sourceLocations: false` to remove both. Production builds record no location.
