---
"@stillwind/integration": patch
---

With `emission: "split"`, a production build now emits fewer stylesheets, so a page needs fewer requests. The build joins the utility rules of producers that the same client entries load into one stylesheet, and joins the shared support before and after the utilities, such as the `@layer properties` block, into the first shared stylesheet. Rules of a producer that only server code imports keep their own stylesheet. A server-rendered page that needs one producer of a joined stylesheet also loads the utility rules of the other producers in it. Development keeps one stylesheet for each occurrence.
