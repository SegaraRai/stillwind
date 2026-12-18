---
"stillwind": patch
---

Editor completion, hover, sorting, and lint fixes now parse each source with its own dialect instead of as TSX, so angle-bracket type assertions such as `<Card>value` in TypeScript files no longer disturb them. When a source has a syntax error that the parser cannot recover from, such as an unclosed string, these features use only the code up to the end of the line that contains the error.
