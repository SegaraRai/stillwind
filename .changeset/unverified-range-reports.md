---
"@stillwind/cli": patch
"@stillwind/integration": patch
---

`stillwind check` and `stillwind lint` report a value that cannot be analyzed only once, as an execution failure of the file that contains the value. Previously, every file that imported the component repeated the failure. The failure now shows the line and column of the value instead of a byte range. When the value has the general `StyleResult` type, such as a component prop that receives the styles of its caller, the message suggests typing the prop as `StyleProps` and passing `style.forward(prop)`.
