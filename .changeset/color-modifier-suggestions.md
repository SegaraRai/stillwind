---
"stillwind": patch
"@stillwind/cli": patch
---

Linting and editor diagnostics are fast again for arbitrary colors with an opacity modifier in utilities that only set a color, such as `bg-[#f00]/50` and `fill-[#f00]/50`. Since 0.19.0, the search for a shorter utility compared the CSS of every theme color for each of these candidates. One search takes less than 1 ms instead of about 40 ms.
