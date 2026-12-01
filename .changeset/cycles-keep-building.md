---
"stillwind": minor
---

Two modules that build styles on bases from each other now compile when the styles themselves do not form a cycle. Previously this failed the build with SW11002, which is removed. Stillwind keeps one of the module orders, as it already did for files that import components from each other.

`cyclic-style-order` now reports a cycle only when the files on it set the same property under the same CSS variants. A cycle between files that set different properties, such as mutually recursive `Tree` and `TreeItem` components, is no longer reported, because the order does not change any value. The finding now names the competing properties.
