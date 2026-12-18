---
"stillwind": minor
---

Vue components are now converted with `@vue/content-mapper` 4.0.0-alpha.13, the TypeScript 7.1 content mapper of Vue, instead of `@vue/language-core` 3. Replace `@vue/language-core` with `@vue/content-mapper@4.0.0-alpha.13` in Vue applications; Stillwind requires that exact version. Applications do not need TypeScript 7: the converter uses the TypeScript 7 port that Stillwind installs.
