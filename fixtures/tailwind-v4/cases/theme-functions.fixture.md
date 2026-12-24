# Theme and value functions

## `functions.media-conditions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-media --wide (width >= --theme(--breakpoint-lg));

@media (width >= --theme(--breakpoint-md)) {
  .token {
    color: red;
  }
}

@media (min-width: theme(--breakpoint-md)) and (max-width: theme(--breakpoint-lg)) {
  .value {
    color: red;
  }
}

@media (width >= --theme(--breakpoint-nope, 30rem)) {
  .fallback {
    color: red;
  }
}

.nested {
  @media (width >= calc(--theme(--breakpoint-md) + 1px)) {
    color: red;
  }
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
@custom-media --wide (width >= 64rem);
@media (width >= 48rem) {
  .token {
    color: red;
  }
}
@media (min-width: 48rem) and (max-width: 64rem) {
  .value {
    color: red;
  }
}
@media (width >= 30rem) {
  .fallback {
    color: red;
  }
}
@media (width >= calc(48rem + 1px)) {
  .nested {
    color: red;
  }
}
```

## `functions.container-conditions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@container (width >= --theme(--container-md)) {
  .token {
    color: red;
  }
}

@container sidebar (width >= theme(--container-md)) {
  .value {
    color: red;
  }
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
@container (width >= 28rem) {
  .token {
    color: red;
  }
}
@container sidebar (width >= 28rem) {
  .value {
    color: red;
  }
}
```

## `functions.supports-conditions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@supports (color: --theme(--color-red-500)) {
  .token {
    color: red;
  }
}

@supports (color: theme(--color-red-500)) {
  .value {
    color: red;
  }
}

@supports (width: --spacing(4)) and (color: --alpha(red / 50%)) {
  .functions {
    color: red;
  }
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
@supports (color: oklch(63.7% 0.237 25.331)) {
  .token {
    color: red;
  }
  .value {
    color: red;
  }
}
@supports (width: calc(var(--spacing) * 4)) and (color: color-mix(in oklab, red 50%, transparent)) {
  .functions {
    color: red;
  }
}
```

## `functions.definition-conditions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant wide (@media (width >= --theme(--breakpoint-md)));
@custom-variant wide-block {
  @media (width >= theme(--breakpoint-md)) {
    &:hover {
      @slot;
    }
  }
}
@custom-variant roomy (@container (width >= --theme(--container-md)));
@custom-variant spaced (@supports (width: --spacing(4)));

@utility responsive {
  @media (width >= --theme(--breakpoint-md)) {
    color: red;
  }
}
```

### Candidates

```text
wide:flex not-wide:flex wide-block:flex group-wide-block:flex roomy:flex spaced:flex responsive hover:responsive
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  @media (width >= 48rem) {
    .responsive {
      color: red;
    }
  }
  @media not (width >= 48rem) {
    .not-wide\:flex {
      display: flex;
    }
  }
  @media (width >= 48rem) {
    :is(:where(.group):hover .group-wide-block\:flex) {
      display: flex;
    }
  }
  @media (hover: hover) {
    @media (width >= 48rem) {
      .hover\:responsive:hover {
        color: red;
      }
    }
  }
  @media (width >= 48rem) {
    .wide\:flex {
      display: flex;
    }
    .wide-block\:flex:hover {
      display: flex;
    }
  }
  @container (width >= 28rem) {
    .roomy\:flex {
      display: flex;
    }
  }
  @supports (width: calc(var(--spacing) * 4)) {
    .spaced\:flex {
      display: flex;
    }
  }
}
```

## `functions.arbitrary-variant-conditions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
[@media(width>=--theme(--breakpoint-md))]:flex [@media_(min-width:theme(--breakpoint-md))]:flex [@container(width>=theme(--container-md))]:flex [@supports(width:--spacing(4))]:flex not-[@media(width>=theme(--breakpoint-md))]:flex min-[--theme(--breakpoint-md)]:flex min-[theme(--breakpoint-md)]:flex md:max-[--theme(--breakpoint-lg)]:flex supports-[color:theme(--color-red-500)]:flex supports-[width:--spacing(4)]:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  @media not (width>=48rem) {
    .not-\[\@media\(width\>\=theme\(--breakpoint-md\)\)\]\:flex {
      display: flex;
    }
  }
  @supports (color:oklch(63.7% 0.237 25.331)) {
    .supports-\[color\:theme\(--color-red-500\)\]\:flex {
      display: flex;
    }
  }
  @supports (width:calc(var(--spacing) * 4)) {
    .supports-\[width\:--spacing\(4\)\]\:flex {
      display: flex;
    }
  }
  @media (width >= 48rem) {
    .min-\[--theme\(--breakpoint-md\)\]\:flex {
      display: flex;
    }
    @media (width < 64rem) {
      .md\:max-\[--theme\(--breakpoint-lg\)\]\:flex {
        display: flex;
      }
    }
    .min-\[theme\(--breakpoint-md\)\]\:flex {
      display: flex;
    }
  }
  @container (width>=28rem) {
    .\[\@container\(width\>\=theme\(--container-md\)\)\]\:flex {
      display: flex;
    }
  }
  @media (min-width:48rem) {
    .\[\@media_\(min-width\:theme\(--breakpoint-md\)\)\]\:flex {
      display: flex;
    }
  }
  @media (width>=48rem) {
    .\[\@media\(width\>\=--theme\(--breakpoint-md\)\)\]\:flex {
      display: flex;
    }
  }
  @supports (width:calc(var(--spacing) * 4)) {
    .\[\@supports\(width\:--spacing\(4\)\)\]\:flex {
      display: flex;
    }
  }
}
```

## `functions.condition-tokens`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --breakpoint-token: --theme(--breakpoint-md);
  --breakpoint-value: theme(--breakpoint-lg);
  --breakpoint-sum: calc(theme(--breakpoint-md) + 1px);
  --container-value: theme(--container-md);
}
```

### Candidates

```text
token:flex max-token:flex value:flex max-value:flex sum:flex @value:flex @max-value:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  @media (width < 48rem) {
    .max-token\:flex {
      display: flex;
    }
  }
  @media (width < 64rem) {
    .max-value\:flex {
      display: flex;
    }
  }
  @media (width >= 48rem) {
    .token\:flex {
      display: flex;
    }
  }
  @media (width >= calc(48rem + 1px)) {
    .sum\:flex {
      display: flex;
    }
  }
  @media (width >= 64rem) {
    .value\:flex {
      display: flex;
    }
  }
  @container (width < 28rem) {
    .\@max-value\:flex {
      display: flex;
    }
  }
  @container (width >= 28rem) {
    .\@value\:flex {
      display: flex;
    }
  }
}
```

## `functions.token-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --radius-spaced: --spacing(4);
  --color-alpha: --alpha(var(--color-red-500) / 50%);
  --color-alpha-literal: --alpha(red / 50%);
  --color-token: --theme(--color-red-500);
}
```

### Candidates

```text
rounded-spaced bg-alpha text-alpha-literal bg-token
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
    --spacing: 0.25rem;
    --radius-spaced: calc(var(--spacing) * 4);
    --color-alpha: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      --color-alpha: color-mix(in oklab, var(--color-red-500) 50%, transparent);
    }
    --color-alpha-literal: color-mix(in oklab, red 50%, transparent);
    --color-token: var(--color-red-500);
  }
}
@layer utilities {
  .rounded-spaced {
    border-radius: var(--radius-spaced);
  }
  .bg-alpha {
    background-color: var(--color-alpha);
  }
  .bg-token {
    background-color: var(--color-token);
  }
  .text-alpha-literal {
    color: var(--color-alpha-literal);
  }
}
```

## `functions.inline-token-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme inline {
  --radius-spaced: --spacing(4);
  --color-alpha: --alpha(red / 50%);
  --color-variable-alpha: --alpha(var(--color-red-500) / 50%);
  --color-token: --theme(--color-red-500);
}
```

### Candidates

```text
rounded-spaced bg-alpha text-alpha bg-variable-alpha bg-token
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
    --spacing: 0.25rem;
  }
}
@layer utilities {
  .rounded-spaced {
    border-radius: calc(var(--spacing) * 4);
  }
  .bg-alpha {
    background-color: color-mix(in oklab, red 50%, transparent);
  }
  .bg-token {
    background-color: var(--color-red-500);
  }
  .bg-variable-alpha {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
    }
  }
  .text-alpha {
    color: color-mix(in oklab, red 50%, transparent);
  }
}
```

## `functions.inline-token-references`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme inline {
  --color-brand: red;
  --color-linked: var(--linked);
}

.token {
  color: --theme(--color-brand);
  background: --theme(--color-linked);
}

.value {
  color: theme(--color-brand);
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
.token {
  color: red;
  background: var(--linked);
}
.value {
  color: red;
}
```

## `functions.inline-keyword`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

.a {
  color: --theme(--color-red-500 inline);
  margin: calc(--theme(--spacing inline) * 2);
}
```

### Candidates

```text
w-[--theme(--spacing_inline)] bg-[--theme(--color-red-500_inline)]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .w-\[--theme\(--spacing_inline\)\] {
    width: 0.25rem;
  }
  .bg-\[--theme\(--color-red-500_inline\)\] {
    background-color: oklch(63.7% 0.237 25.331);
  }
}
.a {
  color: oklch(63.7% 0.237 25.331);
  margin: calc(0.25rem * 2);
}
```

## `functions.utility-declarations`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility token {
  color: --theme(--color-red-500);
  margin: calc(--theme(--spacing) * 2);
  fill: --theme(--color-nope, blue);
}

@utility scaled-* {
  width: calc(--theme(--spacing) * --value(integer));
}

.applied {
  @apply token;
}
```

### Candidates

```text
token hover:token scaled-4
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
    --spacing: 0.25rem;
  }
}
@layer utilities {
  .token {
    color: var(--color-red-500);
    margin: calc(var(--spacing) * 2);
    fill: blue;
  }
  .scaled-4 {
    width: calc(var(--spacing) * 4);
  }
  @media (hover: hover) {
    .hover\:token:hover {
      color: var(--color-red-500);
      margin: calc(var(--spacing) * 2);
      fill: blue;
    }
  }
}
.applied {
  color: var(--color-red-500);
  margin: calc(var(--spacing) * 2);
  fill: blue;
}
```

## `functions.opacity`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

.percentage {
  color: --theme(--color-red-500 / 50%);
}

.number {
  color: --theme(--color-red-500 / 0.5);
}

.alpha {
  color: --alpha(var(--color-red-500) / 20%);
  background: linear-gradient(--alpha(var(--color-red-500) / 20%), red);
}

.variable {
  color: --alpha(var(--color-red-500) / var(--opacity));
}

@keyframes fade {
  to {
    color: --alpha(var(--color-red-500) / 20%);
  }
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
  }
}
@layer utilities;
.percentage {
  color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
  @supports (color: color-mix(in lab, red, red)) {
    color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
  }
}
.number {
  color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
  @supports (color: color-mix(in lab, red, red)) {
    color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
  }
}
.alpha {
  color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 20%, transparent);
  @supports (color: color-mix(in lab, red, red)) {
    color: color-mix(in oklab, var(--color-red-500) 20%, transparent);
  }
  background: linear-gradient(color-mix(in srgb, oklch(63.7% 0.237 25.331) 20%, transparent), red);
  @supports (color: color-mix(in lab, red, red)) {
    background: linear-gradient(color-mix(in oklab, var(--color-red-500) 20%, transparent), red);
  }
}
.variable {
  color: oklch(63.7% 0.237 25.331);
  @supports (color: color-mix(in lab, red, red)) {
    color: color-mix(in oklab, var(--color-red-500) var(--opacity), transparent);
  }
}
@keyframes fade {
  to {
    color: color-mix(in oklab, var(--color-red-500) 20%, transparent);
  }
}
```

## `functions.arbitrary-opacity`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
bg-[theme(--color-red-500/50%)] bg-[theme(--color-red-500/0.5)] bg-[theme(--color-red-500_/_50%)] bg-[--theme(--color-red-500/0.5)] bg-[--theme(--color-red-500/50%)]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
  }
}
@layer utilities {
  .bg-\[--theme\(--color-red-500\/0\.5\)\] {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
    }
  }
  .bg-\[--theme\(--color-red-500\/50\%\)\] {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
    }
  }
  .bg-\[theme\(--color-red-500\/0\.5\)\] {
    background-color: color-mix(in oklab, oklch(63.7% 0.237 25.331) 50%, transparent);
  }
  .bg-\[theme\(--color-red-500\/50\%\)\] {
    background-color: color-mix(in oklab, oklch(63.7% 0.237 25.331) 50%, transparent);
  }
}
```

## `functions.fallbacks`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

.initial {
  color: --theme(--color-nope, initial);
}

.opacity {
  color: --theme(--color-nope / 50%, blue);
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
.initial {
  color: initial;
}
.opacity {
  color: blue;
}
```

## `functions.authored-theme-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

.a {
  color: theme(--color-red-500);
  margin: calc(theme(--spacing) * 2);
  fill: theme("--color-red-500");
  background: theme(--color-red-500 / 50%);
}

@utility legacy {
  color: theme(--color-red-500);
}
```

### Candidates

```text
legacy
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .legacy {
    color: oklch(63.7% 0.237 25.331);
  }
}
.a {
  color: oklch(63.7% 0.237 25.331);
  margin: calc(0.25rem * 2);
  fill: oklch(63.7% 0.237 25.331);
  background: color-mix(in oklab, oklch(63.7% 0.237 25.331) 50%, transparent);
}
```

## `functions.spacing-lengths`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --spacing: 0.25rem;
}
.a {
  margin: --spacing(0px);
  padding: --spacing(1px);
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --spacing: 0.25rem;
  }
}
@layer utilities;
.a {
  margin: 0px;
  padding: var(--spacing);
}
```

## `functions.initial-fallback-chain`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme reference {
  --default-font-family: --theme(--font-family, initial);
}
.a {
  font-family: --theme(--default-font-family, Potato Sans, sans-serif);
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
.a {
  font-family: var(--default-font-family, Potato Sans, sans-serif);
}
```
