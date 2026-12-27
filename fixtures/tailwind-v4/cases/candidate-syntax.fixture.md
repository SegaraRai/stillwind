# Candidate grammar, arbitrary values, modifiers, and arbitrary variants

## `candidate.grammar-and-arbitrary-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
!flex flex! -mt-4 w-(--sidebar) [--sidebar:16rem] [color:rebeccapurple] [@supports(display:grid)]:grid supports-[display:grid]:grid content-['hello']
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --spacing: 0.25rem;
  }
}
@layer utilities {
  .-mt-4 {
    margin-top: calc(var(--spacing) * -4);
  }
  .\!flex {
    display: flex !important;
  }
  .flex\! {
    display: flex !important;
  }
  .w-\(--sidebar\) {
    width: var(--sidebar);
  }
  .\[color\:rebeccapurple\] {
    color: rebeccapurple;
  }
  .content-\[\'hello\'\] {
    --tw-content: 'hello';
    content: var(--tw-content);
  }
  .\[--sidebar\:16rem\] {
    --sidebar: 16rem;
  }
  @supports (display:grid) {
    .supports-\[display\:grid\]\:grid {
      display: grid;
    }
    .\[\@supports\(display\:grid\)\]\:grid {
      display: grid;
    }
  }
}
@property --tw-content {
  syntax: "*";
  inherits: false;
  initial-value: "";
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-content: "";
    }
  }
}
```

## `candidate.typed-arbitrary-values-modifiers-and-escaping`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
text-[length:1.25rem] text-(length:--font-size) bg-red-500/50 bg-red-500/[.35] text-sm/6 w-1/2 grid-cols-[200px_1fr] content-['hello_world'] content-['hello\_world'] -translate-x-[calc(100%_-_1rem)] [&:nth-child(3)]:bg-red-500
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
    --spacing: 0.25rem;
    --text-sm: 0.875rem;
  }
}
@layer utilities {
  .w-1\/2 {
    width: calc(1 / 2 * 100%);
  }
  .-translate-x-\[calc\(100\%_-_1rem\)\] {
    --tw-translate-x: calc(calc(100% - 1rem) * -1);
    translate: var(--tw-translate-x) var(--tw-translate-y);
  }
  .grid-cols-\[200px_1fr\] {
    grid-template-columns: 200px 1fr;
  }
  .bg-red-500\/50 {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
    }
  }
  .bg-red-500\/\[\.35\] {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 35%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) 35%, transparent);
    }
  }
  .text-sm\/6 {
    font-size: var(--text-sm);
    line-height: calc(var(--spacing) * 6);
  }
  .text-\(length\:--font-size\) {
    font-size: var(--font-size);
  }
  .text-\[length\:1\.25rem\] {
    font-size: 1.25rem;
  }
  .content-\[\'hello\\_world\'\] {
    --tw-content: 'hello_world';
    content: var(--tw-content);
  }
  .content-\[\'hello_world\'\] {
    --tw-content: 'hello world';
    content: var(--tw-content);
  }
  .\[\&\:nth-child\(3\)\]\:bg-red-500:nth-child(3) {
    background-color: var(--color-red-500);
  }
}
@property --tw-translate-x {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-translate-y {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-translate-z {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-content {
  syntax: "*";
  inherits: false;
  initial-value: "";
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-translate-x: 0;
      --tw-translate-y: 0;
      --tw-translate-z: 0;
      --tw-content: "";
    }
  }
}
```

## `candidate.untyped-variables`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
border-(--x) border-[var(--x)] from-(--x) via-(--x) to-(--x) text-(--x) text-[var(--x)] font-(--x) stroke-(--x) shadow-(--x) shadow-[var(--x)] drop-shadow-(--x) inset-shadow-(--x) transition-(--x) font-[500] font-light inset-shadow-[0_1px_red] transition-[opacity]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --font-weight-light: 300;
    --default-transition-duration: 150ms;
    --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
  }
}
@layer utilities {
  .border-\(--x\) {
    border-color: var(--x);
  }
  .border-\[var\(--x\)\] {
    border-color: var(--x);
  }
  .from-\(--x\) {
    --tw-gradient-from: var(--x);
    --tw-gradient-stops: var(--tw-gradient-via-stops, var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-to) var(--tw-gradient-to-position));
  }
  .via-\(--x\) {
    --tw-gradient-via: var(--x);
    --tw-gradient-via-stops: var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-via) var(--tw-gradient-via-position), var(--tw-gradient-to) var(--tw-gradient-to-position);
    --tw-gradient-stops: var(--tw-gradient-via-stops);
  }
  .to-\(--x\) {
    --tw-gradient-to: var(--x);
    --tw-gradient-stops: var(--tw-gradient-via-stops, var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-to) var(--tw-gradient-to-position));
  }
  .stroke-\(--x\) {
    stroke: var(--x);
  }
  .font-\(--x\) {
    --tw-font-weight: var(--x);
    font-weight: var(--x);
  }
  .font-\[500\] {
    --tw-font-weight: 500;
    font-weight: 500;
  }
  .font-light {
    --tw-font-weight: var(--font-weight-light);
    font-weight: var(--font-weight-light);
  }
  .text-\(--x\) {
    color: var(--x);
  }
  .text-\[var\(--x\)\] {
    color: var(--x);
  }
  .shadow-\(--x\) {
    --tw-shadow: var(--x);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .shadow-\[var\(--x\)\] {
    --tw-shadow: var(--x);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .inset-shadow-\(--x\) {
    --tw-inset-shadow: inset var(--x);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .inset-shadow-\[0_1px_red\] {
    --tw-inset-shadow: inset 0 1px var(--tw-inset-shadow-color, red);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .drop-shadow-\(--x\) {
    --tw-drop-shadow-size: drop-shadow(var(--x));
    --tw-drop-shadow: var(--tw-drop-shadow-size);
    filter: var(--tw-blur, ) var(--tw-brightness, ) var(--tw-contrast, ) var(--tw-grayscale, ) var(--tw-hue-rotate, ) var(--tw-invert, ) var(--tw-saturate, ) var(--tw-sepia, ) var(--tw-drop-shadow, );
  }
  .transition-\(--x\) {
    transition-property: var(--x);
    transition-timing-function: var(--tw-ease, var(--default-transition-timing-function));
    transition-duration: var(--tw-duration, var(--default-transition-duration));
  }
  .transition-\[opacity\] {
    transition-property: opacity;
    transition-timing-function: var(--tw-ease, var(--default-transition-timing-function));
    transition-duration: var(--tw-duration, var(--default-transition-duration));
  }
}
@property --tw-gradient-position {
  syntax: "*";
  inherits: false;
}
@property --tw-gradient-from {
  syntax: "<color>";
  inherits: false;
  initial-value: #0000;
}
@property --tw-gradient-via {
  syntax: "<color>";
  inherits: false;
  initial-value: #0000;
}
@property --tw-gradient-to {
  syntax: "<color>";
  inherits: false;
  initial-value: #0000;
}
@property --tw-gradient-stops {
  syntax: "*";
  inherits: false;
}
@property --tw-gradient-via-stops {
  syntax: "*";
  inherits: false;
}
@property --tw-gradient-from-position {
  syntax: "<length-percentage>";
  inherits: false;
  initial-value: 0%;
}
@property --tw-gradient-via-position {
  syntax: "<length-percentage>";
  inherits: false;
  initial-value: 50%;
}
@property --tw-gradient-to-position {
  syntax: "<length-percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-font-weight {
  syntax: "*";
  inherits: false;
}
@property --tw-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-inset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-ring-inset {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-offset-width {
  syntax: "<length>";
  inherits: false;
  initial-value: 0px;
}
@property --tw-ring-offset-color {
  syntax: "*";
  inherits: false;
  initial-value: #fff;
}
@property --tw-ring-offset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-blur {
  syntax: "*";
  inherits: false;
}
@property --tw-brightness {
  syntax: "*";
  inherits: false;
}
@property --tw-contrast {
  syntax: "*";
  inherits: false;
}
@property --tw-grayscale {
  syntax: "*";
  inherits: false;
}
@property --tw-hue-rotate {
  syntax: "*";
  inherits: false;
}
@property --tw-invert {
  syntax: "*";
  inherits: false;
}
@property --tw-opacity {
  syntax: "*";
  inherits: false;
}
@property --tw-saturate {
  syntax: "*";
  inherits: false;
}
@property --tw-sepia {
  syntax: "*";
  inherits: false;
}
@property --tw-drop-shadow {
  syntax: "*";
  inherits: false;
}
@property --tw-drop-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-drop-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-drop-shadow-size {
  syntax: "*";
  inherits: false;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-gradient-position: initial;
      --tw-gradient-from: #0000;
      --tw-gradient-via: #0000;
      --tw-gradient-to: #0000;
      --tw-gradient-stops: initial;
      --tw-gradient-via-stops: initial;
      --tw-gradient-from-position: 0%;
      --tw-gradient-via-position: 50%;
      --tw-gradient-to-position: 100%;
      --tw-font-weight: initial;
      --tw-shadow: 0 0 #0000;
      --tw-shadow-color: initial;
      --tw-shadow-alpha: 100%;
      --tw-inset-shadow: 0 0 #0000;
      --tw-inset-shadow-color: initial;
      --tw-inset-shadow-alpha: 100%;
      --tw-ring-color: initial;
      --tw-ring-shadow: 0 0 #0000;
      --tw-inset-ring-color: initial;
      --tw-inset-ring-shadow: 0 0 #0000;
      --tw-ring-inset: initial;
      --tw-ring-offset-width: 0px;
      --tw-ring-offset-color: #fff;
      --tw-ring-offset-shadow: 0 0 #0000;
      --tw-blur: initial;
      --tw-brightness: initial;
      --tw-contrast: initial;
      --tw-grayscale: initial;
      --tw-hue-rotate: initial;
      --tw-invert: initial;
      --tw-opacity: initial;
      --tw-saturate: initial;
      --tw-sepia: initial;
      --tw-drop-shadow: initial;
      --tw-drop-shadow-color: initial;
      --tw-drop-shadow-alpha: 100%;
      --tw-drop-shadow-size: initial;
    }
  }
}
```

## `candidate.theme-function-in-arbitrary-properties`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
[--x:theme(--color-red-500)]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .\[--x\:theme\(--color-red-500\)\] {
    --x: oklch(63.7% 0.237 25.331);
  }
}
```

## `candidate.arbitrary-value-functions-and-typed-variables`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
p-[calc(1rem+2px)] m-[calc(100%-2*var(--x))] bg-[theme(--color-red-500)] w-[theme(--spacing)] bg-red-500/[50%] font-[family-name:var(--x)] outline-(length:--x) outline-(--x) outline-[3px] ring-(length:--x) ring-(--x) ring-[3px] decoration-(length:--x) decoration-(--x) decoration-[3px] rotate-(--x) -rotate-(--x) rotate-[45deg] duration-(--x) duration-[2s]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
  }
}
@layer utilities {
  .m-\[calc\(100\%-2\*var\(--x\)\)\] {
    margin: calc(100% - 2 * var(--x));
  }
  .w-\[theme\(--spacing\)\] {
    width: 0.25rem;
  }
  .-rotate-\(--x\) {
    rotate: calc(var(--x) * -1);
  }
  .rotate-\(--x\) {
    rotate: var(--x);
  }
  .rotate-\[45deg\] {
    rotate: 45deg;
  }
  .bg-\[theme\(--color-red-500\)\] {
    background-color: oklch(63.7% 0.237 25.331);
  }
  .bg-red-500\/\[50\%\] {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) 50%, transparent);
    }
  }
  .p-\[calc\(1rem\+2px\)\] {
    padding: calc(1rem + 2px);
  }
  .font-\[family-name\:var\(--x\)\] {
    font-family: var(--x);
  }
  .decoration-\(--x\) {
    text-decoration-color: var(--x);
  }
  .decoration-\(length\:--x\) {
    text-decoration-thickness: var(--x);
  }
  .decoration-\[3px\] {
    text-decoration-thickness: 3px;
  }
  .ring-\(length\:--x\) {
    --tw-ring-shadow: var(--tw-ring-inset, ) 0 0 0 calc(var(--x) + var(--tw-ring-offset-width)) var(--tw-ring-color, currentcolor);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .ring-\[3px\] {
    --tw-ring-shadow: var(--tw-ring-inset, ) 0 0 0 calc(3px + var(--tw-ring-offset-width)) var(--tw-ring-color, currentcolor);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .ring-\(--x\) {
    --tw-ring-color: var(--x);
  }
  .outline-\(length\:--x\) {
    outline-style: var(--tw-outline-style);
    outline-width: var(--x);
  }
  .outline-\[3px\] {
    outline-style: var(--tw-outline-style);
    outline-width: 3px;
  }
  .outline-\(--x\) {
    outline-color: var(--x);
  }
  .duration-\(--x\) {
    --tw-duration: var(--x);
    transition-duration: var(--x);
  }
  .duration-\[2s\] {
    --tw-duration: 2s;
    transition-duration: 2s;
  }
}
@property --tw-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-inset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-ring-inset {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-offset-width {
  syntax: "<length>";
  inherits: false;
  initial-value: 0px;
}
@property --tw-ring-offset-color {
  syntax: "*";
  inherits: false;
  initial-value: #fff;
}
@property --tw-ring-offset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-outline-style {
  syntax: "*";
  inherits: false;
  initial-value: solid;
}
@property --tw-duration {
  syntax: "*";
  inherits: false;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-shadow: 0 0 #0000;
      --tw-shadow-color: initial;
      --tw-shadow-alpha: 100%;
      --tw-inset-shadow: 0 0 #0000;
      --tw-inset-shadow-color: initial;
      --tw-inset-shadow-alpha: 100%;
      --tw-ring-color: initial;
      --tw-ring-shadow: 0 0 #0000;
      --tw-inset-ring-color: initial;
      --tw-inset-ring-shadow: 0 0 #0000;
      --tw-ring-inset: initial;
      --tw-ring-offset-width: 0px;
      --tw-ring-offset-color: #fff;
      --tw-ring-offset-shadow: 0 0 #0000;
      --tw-outline-style: solid;
      --tw-duration: initial;
    }
  }
}
```

## `candidate.unused-modifiers`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
h-full/foo min-w-min/foo inset-x-4/foo -inset-x-4/foo inset-[4px]/foo basis-full/foo -translate-[var(--value)]/foo max-w-max/foo
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
```

## `candidate.negative-bare-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
z--1 grow--1 shrink--1 aspect--4/3 aspect-4/-3 scale-z--1 brightness--50 from--5% mask-t-from--2 accent-red-500/-50
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
```

## `candidate.bare-number-spellings`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
grow-1.5 shrink-1.5 from-2.5% from-25.0% mask-t-from-2.8175 mask-conic-from-2.5% px-0.375 px-2.50 px-.75
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
```

## `candidate.screen-arbitrary-width`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
max-w-screen-[4px]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
```

## `candidate.arbitrary-property-modifiers`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --opacity-half: 0.5;
}
```

### Candidates

```text
[color:red]/half [color:red]/not-a-percentage [color:red]/50
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --opacity-half: 0.5;
  }
}
@layer utilities {
  .\[color\:red\]\/50 {
    color: color-mix(in oklab, red 50%, transparent);
  }
  .\[color\:red\]\/half {
    color: color-mix(in srgb, red 0.5, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      color: color-mix(in oklab, red var(--opacity-half), transparent);
    }
  }
}
```

## `candidate.gradient-interpolation-modifiers`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
bg-linear-to-r/[longer] bg-linear-to-r/[in_hsl_longer_hue] bg-linear-45/[in_hsl_longer_hue] bg-conic/[in_hsl_longer_hue] bg-conic-45/[in_hsl_longer_hue] bg-radial/[in_hsl_longer_hue]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .bg-linear-45\/\[in_hsl_longer_hue\] {
    --tw-gradient-position: 45deg;
    @supports (background-image: linear-gradient(in lab, red, red)) {
      --tw-gradient-position: 45deg in hsl longer hue;
    }
    background-image: linear-gradient(var(--tw-gradient-stops));
  }
  .bg-linear-to-r\/\[in_hsl_longer_hue\] {
    --tw-gradient-position: to right;
    @supports (background-image: linear-gradient(in lab, red, red)) {
      --tw-gradient-position: to right in hsl longer hue;
    }
    background-image: linear-gradient(var(--tw-gradient-stops));
  }
  .bg-linear-to-r\/\[longer\] {
    --tw-gradient-position: to right;
    @supports (background-image: linear-gradient(in lab, red, red)) {
      --tw-gradient-position: to right longer;
    }
    background-image: linear-gradient(var(--tw-gradient-stops));
  }
  .bg-conic-45\/\[in_hsl_longer_hue\] {
    --tw-gradient-position: from 45deg in hsl longer hue;
    background-image: conic-gradient(var(--tw-gradient-stops));
  }
  .bg-conic\/\[in_hsl_longer_hue\] {
    --tw-gradient-position: in hsl longer hue;
    background-image: conic-gradient(var(--tw-gradient-stops));
  }
  .bg-radial\/\[in_hsl_longer_hue\] {
    --tw-gradient-position: in hsl longer hue;
    background-image: radial-gradient(var(--tw-gradient-stops));
  }
}
```

## `candidate.type-hints`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
bg-[length:120px_120px] mask-[url:var(--x)] mask-[size:120px_120px] mask-[length:120px_120px] mask-[position:120px_120px] stroke-[number:var(--x)] outline-[number:var(--x)] outline-[percentage:var(--x)] inset-ring-[length:var(--x)] text-[absolute-size:var(--x)] text-[relative-size:var(--x)] font-[generic-name:var(--x)]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities {
  .mask-\[url\:var\(--x\)\] {
    mask-image: var(--x);
  }
  .bg-\[length\:120px_120px\] {
    background-size: 120px 120px;
  }
  .mask-\[length\:120px_120px\] {
    mask-size: 120px 120px;
  }
  .mask-\[size\:120px_120px\] {
    mask-size: 120px 120px;
  }
  .mask-\[position\:120px_120px\] {
    mask-position: 120px 120px;
  }
  .stroke-\[number\:var\(--x\)\] {
    stroke-width: var(--x);
  }
  .font-\[generic-name\:var\(--x\)\] {
    font-family: var(--x);
  }
  .text-\[absolute-size\:var\(--x\)\] {
    font-size: var(--x);
  }
  .text-\[relative-size\:var\(--x\)\] {
    font-size: var(--x);
  }
  .inset-ring-\[length\:var\(--x\)\] {
    --tw-inset-ring-shadow: inset 0 0 0 var(--x) var(--tw-inset-ring-color, currentcolor);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .outline-\[number\:var\(--x\)\] {
    outline-style: var(--tw-outline-style);
    outline-width: var(--x);
  }
  .outline-\[percentage\:var\(--x\)\] {
    outline-style: var(--tw-outline-style);
    outline-width: var(--x);
  }
}
@property --tw-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-inset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-ring-inset {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-offset-width {
  syntax: "<length>";
  inherits: false;
  initial-value: 0px;
}
@property --tw-ring-offset-color {
  syntax: "*";
  inherits: false;
  initial-value: #fff;
}
@property --tw-ring-offset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-outline-style {
  syntax: "*";
  inherits: false;
  initial-value: solid;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-shadow: 0 0 #0000;
      --tw-shadow-color: initial;
      --tw-shadow-alpha: 100%;
      --tw-inset-shadow: 0 0 #0000;
      --tw-inset-shadow-color: initial;
      --tw-inset-shadow-alpha: 100%;
      --tw-ring-color: initial;
      --tw-ring-shadow: 0 0 #0000;
      --tw-inset-ring-color: initial;
      --tw-inset-ring-shadow: 0 0 #0000;
      --tw-ring-inset: initial;
      --tw-ring-offset-width: 0px;
      --tw-ring-offset-color: #fff;
      --tw-ring-offset-shadow: 0 0 #0000;
      --tw-outline-style: solid;
    }
  }
}
```

## `candidate.inferred-value-types`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
mask-[cover] mask-[contain] mask-[50%] mask-[120px] mask-[120px_120px] mask-linear-[3rad] mask-conic-[3rad] mask-radial-[25%_25%] mask-radial-at-[25%] inset-ring-[12px] ring-offset-[var(--x)]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities {
  .mask-linear-\[3rad\] {
    mask-image: var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic);
    mask-composite: intersect;
    --tw-mask-linear: linear-gradient(var(--tw-mask-linear-stops, var(--tw-mask-linear-position)));
    --tw-mask-linear-position: 3rad;
  }
  .mask-radial-\[25\%_25\%\] {
    mask-image: var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic);
    mask-composite: intersect;
    --tw-mask-radial: radial-gradient(var(--tw-mask-radial-stops, var(--tw-mask-radial-size)));
    --tw-mask-radial-size: 25% 25%;
  }
  .mask-conic-\[3rad\] {
    mask-image: var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic);
    mask-composite: intersect;
    --tw-mask-conic: conic-gradient(var(--tw-mask-conic-stops, var(--tw-mask-conic-position)));
    --tw-mask-conic-position: 3rad;
  }
  .mask-radial-at-\[25\%\] {
    --tw-mask-radial-position: 25%;
  }
  .mask-\[contain\] {
    mask-size: contain;
  }
  .mask-\[cover\] {
    mask-size: cover;
  }
  .mask-\[50\%\] {
    mask-position: 50%;
  }
  .mask-\[120px\] {
    mask-position: 120px;
  }
  .mask-\[120px_120px\] {
    mask-position: 120px 120px;
  }
  .inset-ring-\[12px\] {
    --tw-inset-ring-shadow: inset 0 0 0 12px var(--tw-inset-ring-color, currentcolor);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .ring-offset-\[var\(--x\)\] {
    --tw-ring-offset-color: var(--x);
  }
}
@property --tw-mask-linear {
  syntax: "*";
  inherits: false;
  initial-value: linear-gradient(#fff, #fff);
}
@property --tw-mask-radial {
  syntax: "*";
  inherits: false;
  initial-value: linear-gradient(#fff, #fff);
}
@property --tw-mask-conic {
  syntax: "*";
  inherits: false;
  initial-value: linear-gradient(#fff, #fff);
}
@property --tw-mask-linear-position {
  syntax: "*";
  inherits: false;
  initial-value: 0deg;
}
@property --tw-mask-linear-from-position {
  syntax: "*";
  inherits: false;
  initial-value: 0%;
}
@property --tw-mask-linear-to-position {
  syntax: "*";
  inherits: false;
  initial-value: 100%;
}
@property --tw-mask-linear-from-color {
  syntax: "*";
  inherits: false;
  initial-value: black;
}
@property --tw-mask-linear-to-color {
  syntax: "*";
  inherits: false;
  initial-value: transparent;
}
@property --tw-mask-radial-from-position {
  syntax: "*";
  inherits: false;
  initial-value: 0%;
}
@property --tw-mask-radial-to-position {
  syntax: "*";
  inherits: false;
  initial-value: 100%;
}
@property --tw-mask-radial-from-color {
  syntax: "*";
  inherits: false;
  initial-value: black;
}
@property --tw-mask-radial-to-color {
  syntax: "*";
  inherits: false;
  initial-value: transparent;
}
@property --tw-mask-radial-shape {
  syntax: "*";
  inherits: false;
  initial-value: ellipse;
}
@property --tw-mask-radial-size {
  syntax: "*";
  inherits: false;
  initial-value: farthest-corner;
}
@property --tw-mask-radial-position {
  syntax: "*";
  inherits: false;
  initial-value: center;
}
@property --tw-mask-conic-position {
  syntax: "*";
  inherits: false;
  initial-value: 0deg;
}
@property --tw-mask-conic-from-position {
  syntax: "*";
  inherits: false;
  initial-value: 0%;
}
@property --tw-mask-conic-to-position {
  syntax: "*";
  inherits: false;
  initial-value: 100%;
}
@property --tw-mask-conic-from-color {
  syntax: "*";
  inherits: false;
  initial-value: black;
}
@property --tw-mask-conic-to-color {
  syntax: "*";
  inherits: false;
  initial-value: transparent;
}
@property --tw-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-inset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@property --tw-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-inset-ring-color {
  syntax: "*";
  inherits: false;
}
@property --tw-inset-ring-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@property --tw-ring-inset {
  syntax: "*";
  inherits: false;
}
@property --tw-ring-offset-width {
  syntax: "<length>";
  inherits: false;
  initial-value: 0px;
}
@property --tw-ring-offset-color {
  syntax: "*";
  inherits: false;
  initial-value: #fff;
}
@property --tw-ring-offset-shadow {
  syntax: "*";
  inherits: false;
  initial-value: 0 0 #0000;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-mask-linear: linear-gradient(#fff, #fff);
      --tw-mask-radial: linear-gradient(#fff, #fff);
      --tw-mask-conic: linear-gradient(#fff, #fff);
      --tw-mask-linear-position: 0deg;
      --tw-mask-linear-from-position: 0%;
      --tw-mask-linear-to-position: 100%;
      --tw-mask-linear-from-color: black;
      --tw-mask-linear-to-color: transparent;
      --tw-mask-radial-from-position: 0%;
      --tw-mask-radial-to-position: 100%;
      --tw-mask-radial-from-color: black;
      --tw-mask-radial-to-color: transparent;
      --tw-mask-radial-shape: ellipse;
      --tw-mask-radial-size: farthest-corner;
      --tw-mask-radial-position: center;
      --tw-mask-conic-position: 0deg;
      --tw-mask-conic-from-position: 0%;
      --tw-mask-conic-to-position: 100%;
      --tw-mask-conic-from-color: black;
      --tw-mask-conic-to-color: transparent;
      --tw-shadow: 0 0 #0000;
      --tw-shadow-color: initial;
      --tw-shadow-alpha: 100%;
      --tw-inset-shadow: 0 0 #0000;
      --tw-inset-shadow-color: initial;
      --tw-inset-shadow-alpha: 100%;
      --tw-ring-color: initial;
      --tw-ring-shadow: 0 0 #0000;
      --tw-inset-ring-color: initial;
      --tw-inset-ring-shadow: 0 0 #0000;
      --tw-ring-inset: initial;
      --tw-ring-offset-width: 0px;
      --tw-ring-offset-color: #fff;
      --tw-ring-offset-shadow: 0 0 #0000;
    }
  }
}
```

## `candidate.inferred-math-functions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
text-[clamp(1rem,var(--x),3rem)] text-[clamp(1rem,var(--x),3rem)]/9 text-[--spacing(2)]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --spacing: 0.25rem;
  }
}
@layer utilities {
  .text-\[clamp\(1rem\,var\(--x\)\,3rem\)\]\/9 {
    font-size: clamp(1rem, var(--x), 3rem);
    line-height: calc(var(--spacing) * 9);
  }
  .text-\[--spacing\(2\)\] {
    font-size: calc(var(--spacing) * 2);
  }
  .text-\[clamp\(1rem\,var\(--x\)\,3rem\)\] {
    font-size: clamp(1rem, var(--x), 3rem);
  }
}
```

## `candidate.arbitrary-zero-spacing`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
space-x-[0px] space-x-[-0px] space-y-[0px]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities {
  :where(.space-y-\[0px\] > :not(:last-child)) {
    --tw-space-y-reverse: 0;
    margin-block-start: 0;
    margin-block-end: 0;
  }
  :where(.space-x-\[-0px\] > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: 0;
    margin-inline-end: 0;
  }
  :where(.space-x-\[0px\] > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: 0;
    margin-inline-end: 0;
  }
}
@property --tw-space-y-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-space-x-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-space-y-reverse: 0;
      --tw-space-x-reverse: 0;
    }
  }
}
```

## `candidate.variable-spacing`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
space-x-(--x) space-x-[var(--x)] space-x-(length:--x) -space-x-(--x) space-x-reverse space-y-(--y)
space-y-reverse
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities {
  :where(.space-y-\(--y\) > :not(:last-child)) {
    --tw-space-y-reverse: 0;
    margin-block-start: calc(var(--y) * var(--tw-space-y-reverse));
    margin-block-end: calc(var(--y) * calc(1 - var(--tw-space-y-reverse)));
  }
  :where(.space-y-reverse > :not(:last-child)) {
    --tw-space-y-reverse: 1;
  }
  :where(.-space-x-\(--x\) > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: calc(calc(var(--x) * -1) * var(--tw-space-x-reverse));
    margin-inline-end: calc(calc(var(--x) * -1) * calc(1 - var(--tw-space-x-reverse)));
  }
  :where(.space-x-\(--x\) > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: calc(var(--x) * var(--tw-space-x-reverse));
    margin-inline-end: calc(var(--x) * calc(1 - var(--tw-space-x-reverse)));
  }
  :where(.space-x-\(length\:--x\) > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: calc(var(--x) * var(--tw-space-x-reverse));
    margin-inline-end: calc(var(--x) * calc(1 - var(--tw-space-x-reverse)));
  }
  :where(.space-x-\[var\(--x\)\] > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: calc(var(--x) * var(--tw-space-x-reverse));
    margin-inline-end: calc(var(--x) * calc(1 - var(--tw-space-x-reverse)));
  }
  :where(.space-x-reverse > :not(:last-child)) {
    --tw-space-x-reverse: 1;
  }
}
@property --tw-space-y-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-space-x-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-space-y-reverse: 0;
      --tw-space-x-reverse: 0;
    }
  }
}
```
