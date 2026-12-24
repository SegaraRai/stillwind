# Theme namespaces and token names

## `theme-namespaces.utility-specific`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --width-a: 1px;
  --min-width-a: 1px;
  --height-a: 1px;
  --height-c: 1px;
  --min-height-a: 1px;
  --max-height-a: 1px;
  --size-b: 1px;
  --margin-a: 1px;
  --padding-a: 1px;
  --gap-a: 1px;
  --space-a: 1px;
  --inset-a: 1px;
  --translate-a: 1px;
  --flex-basis-a: 1px;
  --columns-a: 3;
  --border-width-a: 1px;
  --divide-width-a: 1px;
  --border-spacing-a: 1px;
  --border-color-c: red;
  --divide-color-b: red;
  --drop-shadow-color-a: red;
  --text-shadow-color-a: red;
  --placeholder-color-a: red;
  --background-color-a: red;
  --background-image-b: linear-gradient(red, blue);
  --text-color-a: red;
  --text-decoration-color-a: red;
  --text-decoration-thickness-b: 1px;
  --text-indent-a: 1px;
  --accent-color-a: red;
  --caret-color-a: red;
  --fill-a: red;
  --stroke-a: red;
  --stroke-width-b: 1;
  --outline-color-a: red;
  --outline-width-b: 1px;
  --ring-color-a: red;
  --ring-width-b: 1px;
  --ring-offset-color-a: red;
  --ring-offset-width-b: 1px;
  --box-shadow-color-a: red;
  --gradient-color-stop-positions-b: 10%;
  --scroll-margin-a: 1px;
  --scroll-padding-a: 1px;
}
```

### Candidates

```text
w-a min-w-a h-a min-h-a max-h-a min-h-c size-b m-a mx-a -mt-a ms-a p-a px-a ps-a gap-a gap-x-a space-x-a inset-a top-a -left-a start-a inset-x-a translate-a translate-x-a -translate-y-a basis-a columns-a border-a border-t-a divide-x-a border-spacing-a border-c border-t-c divide-b bg-a bg-a/50 bg-b text-a text-a/50 decoration-a decoration-b indent-a accent-a caret-a fill-a stroke-a stroke-b outline-a outline-b ring-a ring-b ring-offset-a ring-offset-b shadow-a inset-shadow-a drop-shadow-a text-shadow-a placeholder-a from-a from-b via-a scroll-m-a scroll-mx-a scroll-p-a
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --width-a: 1px;
    --min-width-a: 1px;
    --height-a: 1px;
    --height-c: 1px;
    --min-height-a: 1px;
    --max-height-a: 1px;
    --size-b: 1px;
    --margin-a: 1px;
    --padding-a: 1px;
    --gap-a: 1px;
    --space-a: 1px;
    --inset-a: 1px;
    --translate-a: 1px;
    --flex-basis-a: 1px;
    --columns-a: 3;
    --border-width-a: 1px;
    --divide-width-a: 1px;
    --border-spacing-a: 1px;
    --border-color-c: red;
    --divide-color-b: red;
    --drop-shadow-color-a: red;
    --text-shadow-color-a: red;
    --placeholder-color-a: red;
    --background-color-a: red;
    --background-image-b: linear-gradient(red, blue);
    --text-color-a: red;
    --text-decoration-color-a: red;
    --text-decoration-thickness-b: 1px;
    --text-indent-a: 1px;
    --accent-color-a: red;
    --caret-color-a: red;
    --fill-a: red;
    --stroke-a: red;
    --stroke-width-b: 1;
    --outline-color-a: red;
    --outline-width-b: 1px;
    --ring-color-a: red;
    --ring-width-b: 1px;
    --ring-offset-color-a: red;
    --ring-offset-width-b: 1px;
    --box-shadow-color-a: red;
    --gradient-color-stop-positions-b: 10%;
    --scroll-margin-a: 1px;
    --scroll-padding-a: 1px;
  }
}
@layer utilities {
  .inset-a {
    inset: var(--inset-a);
  }
  .inset-x-a {
    inset-inline: var(--inset-a);
  }
  .start-a {
    inset-inline-start: var(--inset-a);
  }
  .top-a {
    top: var(--inset-a);
  }
  .-left-a {
    left: calc(var(--inset-a) * -1);
  }
  .m-a {
    margin: var(--margin-a);
  }
  .mx-a {
    margin-inline: var(--margin-a);
  }
  .ms-a {
    margin-inline-start: var(--margin-a);
  }
  .-mt-a {
    margin-top: calc(var(--margin-a) * -1);
  }
  .size-b {
    width: var(--size-b);
    height: var(--size-b);
  }
  .h-a {
    height: var(--height-a);
  }
  .max-h-a {
    max-height: var(--max-height-a);
  }
  .min-h-a {
    min-height: var(--min-height-a);
  }
  .min-h-c {
    min-height: var(--height-c);
  }
  .w-a {
    width: var(--width-a);
  }
  .min-w-a {
    min-width: var(--min-width-a);
  }
  .basis-a {
    flex-basis: var(--flex-basis-a);
  }
  .border-spacing-a {
    --tw-border-spacing-x: var(--border-spacing-a);
    --tw-border-spacing-y: var(--border-spacing-a);
    border-spacing: var(--tw-border-spacing-x) var(--tw-border-spacing-y);
  }
  .translate-a {
    --tw-translate-x: var(--translate-a);
    --tw-translate-y: var(--translate-a);
    translate: var(--tw-translate-x) var(--tw-translate-y);
  }
  .translate-x-a {
    --tw-translate-x: var(--translate-a);
    translate: var(--tw-translate-x) var(--tw-translate-y);
  }
  .-translate-y-a {
    --tw-translate-y: calc(var(--translate-a) * -1);
    translate: var(--tw-translate-x) var(--tw-translate-y);
  }
  .scroll-m-a {
    scroll-margin: var(--scroll-margin-a);
  }
  .scroll-mx-a {
    scroll-margin-inline: var(--scroll-margin-a);
  }
  .scroll-p-a {
    scroll-padding: var(--scroll-padding-a);
  }
  .columns-a {
    columns: var(--columns-a);
  }
  .gap-a {
    gap: var(--gap-a);
  }
  .gap-x-a {
    column-gap: var(--gap-a);
  }
  :where(.space-x-a > :not(:last-child)) {
    --tw-space-x-reverse: 0;
    margin-inline-start: calc(var(--space-a) * var(--tw-space-x-reverse));
    margin-inline-end: calc(var(--space-a) * calc(1 - var(--tw-space-x-reverse)));
  }
  :where(.divide-x-a > :not(:last-child)) {
    --tw-divide-x-reverse: 0;
    border-inline-style: var(--tw-border-style);
    border-inline-start-width: calc(var(--divide-width-a) * var(--tw-divide-x-reverse));
    border-inline-end-width: calc(var(--divide-width-a) * calc(1 - var(--tw-divide-x-reverse)));
  }
  :where(.divide-b > :not(:last-child)) {
    border-color: var(--divide-color-b);
  }
  .border-a {
    border-style: var(--tw-border-style);
    border-width: var(--border-width-a);
  }
  .border-t-a {
    border-top-style: var(--tw-border-style);
    border-top-width: var(--border-width-a);
  }
  .border-c {
    border-color: var(--border-color-c);
  }
  .border-t-c {
    border-top-color: var(--border-color-c);
  }
  .bg-a {
    background-color: var(--background-color-a);
  }
  .bg-a\/50 {
    background-color: color-mix(in srgb, red 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--background-color-a) 50%, transparent);
    }
  }
  .bg-b {
    background-image: var(--background-image-b);
  }
  .from-a {
    --tw-gradient-from: var(--background-color-a);
    --tw-gradient-stops: var(--tw-gradient-via-stops, var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-to) var(--tw-gradient-to-position));
  }
  .from-b {
    --tw-gradient-from-position: var(--gradient-color-stop-positions-b);
  }
  .via-a {
    --tw-gradient-via: var(--background-color-a);
    --tw-gradient-via-stops: var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-via) var(--tw-gradient-via-position), var(--tw-gradient-to) var(--tw-gradient-to-position);
    --tw-gradient-stops: var(--tw-gradient-via-stops);
  }
  .fill-a {
    fill: var(--fill-a);
  }
  .stroke-a {
    stroke: var(--stroke-a);
  }
  .stroke-b {
    stroke-width: var(--stroke-width-b);
  }
  .p-a {
    padding: var(--padding-a);
  }
  .px-a {
    padding-inline: var(--padding-a);
  }
  .ps-a {
    padding-inline-start: var(--padding-a);
  }
  .indent-a {
    text-indent: var(--text-indent-a);
  }
  .text-a {
    color: var(--text-color-a);
  }
  .text-a\/50 {
    color: color-mix(in srgb, red 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      color: color-mix(in oklab, var(--text-color-a) 50%, transparent);
    }
  }
  .decoration-a {
    text-decoration-color: var(--text-decoration-color-a);
  }
  .decoration-b {
    text-decoration-thickness: var(--text-decoration-thickness-b);
  }
  .placeholder-a::placeholder {
    color: var(--placeholder-color-a);
  }
  .caret-a {
    caret-color: var(--caret-color-a);
  }
  .accent-a {
    accent-color: var(--accent-color-a);
  }
  .ring-b {
    --tw-ring-shadow: var(--tw-ring-inset, ) 0 0 0 calc(var(--ring-width-b) + var(--tw-ring-offset-width)) var(--tw-ring-color, currentcolor);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .shadow-a {
    --tw-shadow-color: red;
    @supports (color: color-mix(in lab, red, red)) {
      --tw-shadow-color: color-mix(in oklab, var(--box-shadow-color-a) var(--tw-shadow-alpha), transparent);
    }
  }
  .ring-a {
    --tw-ring-color: var(--ring-color-a);
  }
  .inset-shadow-a {
    --tw-inset-shadow-color: red;
    @supports (color: color-mix(in lab, red, red)) {
      --tw-inset-shadow-color: color-mix(in oklab, var(--box-shadow-color-a) var(--tw-inset-shadow-alpha), transparent);
    }
  }
  .ring-offset-b {
    --tw-ring-offset-width: var(--ring-offset-width-b);
    --tw-ring-offset-shadow: var(--tw-ring-inset, ) 0 0 0 var(--tw-ring-offset-width) var(--tw-ring-offset-color);
  }
  .ring-offset-a {
    --tw-ring-offset-color: var(--ring-offset-color-a);
  }
  .outline-b {
    outline-style: var(--tw-outline-style);
    outline-width: var(--outline-width-b);
  }
  .outline-a {
    outline-color: var(--outline-color-a);
  }
  .drop-shadow-a {
    --tw-drop-shadow-color: red;
    @supports (color: color-mix(in lab, red, red)) {
      --tw-drop-shadow-color: color-mix(in oklab, var(--drop-shadow-color-a) var(--tw-drop-shadow-alpha), transparent);
    }
    --tw-drop-shadow: var(--tw-drop-shadow-size);
  }
  .text-shadow-a {
    --tw-text-shadow-color: red;
    @supports (color: color-mix(in lab, red, red)) {
      --tw-text-shadow-color: color-mix(in oklab, var(--text-shadow-color-a) var(--tw-text-shadow-alpha), transparent);
    }
  }
}
@property --tw-border-spacing-x {
  syntax: "<length>";
  inherits: false;
  initial-value: 0;
}
@property --tw-border-spacing-y {
  syntax: "<length>";
  inherits: false;
  initial-value: 0;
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
@property --tw-space-x-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-divide-x-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-border-style {
  syntax: "*";
  inherits: false;
  initial-value: solid;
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
@property --tw-text-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-text-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-border-spacing-x: 0;
      --tw-border-spacing-y: 0;
      --tw-translate-x: 0;
      --tw-translate-y: 0;
      --tw-translate-z: 0;
      --tw-space-x-reverse: 0;
      --tw-divide-x-reverse: 0;
      --tw-border-style: solid;
      --tw-gradient-position: initial;
      --tw-gradient-from: #0000;
      --tw-gradient-via: #0000;
      --tw-gradient-to: #0000;
      --tw-gradient-stops: initial;
      --tw-gradient-via-stops: initial;
      --tw-gradient-from-position: 0%;
      --tw-gradient-via-position: 50%;
      --tw-gradient-to-position: 100%;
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
      --tw-text-shadow-color: initial;
      --tw-text-shadow-alpha: 100%;
    }
  }
}
```

## `theme-namespaces.precedence`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --spacing-a: 1px;
  --margin-a: 2px;
  --color-b: red;
  --background-color-b: blue;
  --container-c: 1px;
  --container-4: 3px;
  --width-c: 2px;
}
```

### Candidates

```text
m-a p-a bg-b text-b w-c max-w-c w-4 max-w-4 max-w-5 p-4
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --spacing: 0.25rem;
    --spacing-a: 1px;
    --margin-a: 2px;
    --color-b: red;
    --background-color-b: blue;
    --container-c: 1px;
    --container-4: 3px;
    --width-c: 2px;
  }
}
@layer utilities {
  .m-a {
    margin: var(--margin-a);
  }
  .w-4 {
    width: var(--container-4);
  }
  .w-c {
    width: var(--width-c);
  }
  .max-w-4 {
    max-width: var(--container-4);
  }
  .max-w-5 {
    max-width: calc(var(--spacing) * 5);
  }
  .max-w-c {
    max-width: var(--container-c);
  }
  .bg-b {
    background-color: var(--background-color-b);
  }
  .p-4 {
    padding: calc(var(--spacing) * 4);
  }
  .p-a {
    padding: var(--spacing-a);
  }
  .text-b {
    color: var(--color-b);
  }
}
```

## `theme-namespaces.opacity-modifiers`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --opacity-soft: 0.3;
}
```

### Candidates

```text
bg-red-500/soft text-red-500/soft opacity-soft
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-red-500: oklch(63.7% 0.237 25.331);
    --opacity-soft: 0.3;
  }
}
@layer utilities {
  .bg-red-500\/soft {
    background-color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 0.3, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      background-color: color-mix(in oklab, var(--color-red-500) var(--opacity-soft), transparent);
    }
  }
  .text-red-500\/soft {
    color: color-mix(in srgb, oklch(63.7% 0.237 25.331) 0.3, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      color: color-mix(in oklab, var(--color-red-500) var(--opacity-soft), transparent);
    }
  }
  .opacity-soft {
    opacity: var(--opacity-soft);
  }
}
```

## `theme-namespaces.escaped-names`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --spacing-1\.5: 8px;
  --spacing-1\/2: 9px;
  --spacing-2_5: 7px;
  --spacing-gutter\.wide: 6px;
  --radius-1\.5: 8px;
  --color-brand\.dark: red;
  --color-brand_5: blue;
  --text-1\.5: 3px;
  --container-1\.5: 4px;
  --width-1\/3: 30%;
}
```

### Candidates

```text
p-1.5 -m-1.5 p-1/2 w-1/2 top-1/2 p-2.5 p-gutter.wide rounded-1.5 bg-brand.dark bg-brand.5 text-1.5 max-w-1.5 w-1/3
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --spacing-1\.5: 8px;
    --spacing-1\/2: 9px;
    --spacing-2_5: 7px;
    --spacing-gutter\.wide: 6px;
    --radius-1\.5: 8px;
    --color-brand\.dark: red;
    --color-brand_5: blue;
    --text-1\.5: 3px;
    --width-1\/3: 30%;
  }
}
@layer utilities {
  .top-1\/2 {
    top: var(--spacing-1\/2);
  }
  .-m-1\.5 {
    margin: calc(var(--spacing-1\.5) * -1);
  }
  .w-1\/2 {
    width: var(--spacing-1\/2);
  }
  .w-1\/3 {
    width: var(--width-1\/3);
  }
  .max-w-1\.5 {
    max-width: var(--spacing-1\.5);
  }
  .rounded-1\.5 {
    border-radius: var(--radius-1\.5);
  }
  .bg-brand\.5 {
    background-color: var(--color-brand_5);
  }
  .bg-brand\.dark {
    background-color: var(--color-brand\.dark);
  }
  .p-1\.5 {
    padding: var(--spacing-1\.5);
  }
  .p-1\/2 {
    padding: var(--spacing-1\/2);
  }
  .p-2\.5 {
    padding: var(--spacing-2_5);
  }
  .p-gutter\.wide {
    padding: var(--spacing-gutter\.wide);
  }
  .text-1\.5 {
    font-size: var(--text-1\.5);
  }
}
```

## `theme-namespaces.sub-properties`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --text-title: 2rem;
  --text-title--line-height: 1.2;
  --text-title--letter-spacing: 1px;
  --text-title--font-weight: 700;
  --font-brand: Brand;
  --font-brand--font-feature-settings: "ss01";
  --font-brand--font-variation-settings: "opsz" 32;
  --font-mono--font-feature-settings: "zero";
}
```

### Candidates

```text
text-title text-title/6 font-brand font-mono
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --font-mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', 'Courier New',
    monospace;
    --spacing: 0.25rem;
    --text-title: 2rem;
    --text-title--line-height: 1.2;
    --text-title--letter-spacing: 1px;
    --text-title--font-weight: 700;
    --font-brand: Brand;
    --font-brand--font-feature-settings: "ss01";
    --font-brand--font-variation-settings: "opsz" 32;
    --font-mono--font-feature-settings: "zero";
  }
}
@layer utilities {
  .font-brand {
    font-family: var(--font-brand);
    font-feature-settings: var(--font-brand--font-feature-settings);
    font-variation-settings: var(--font-brand--font-variation-settings);
  }
  .font-mono {
    font-family: var(--font-mono);
    font-feature-settings: var(--font-mono--font-feature-settings);
  }
  .text-title {
    font-size: var(--text-title);
    line-height: var(--tw-leading, var(--text-title--line-height));
    letter-spacing: var(--tw-tracking, var(--text-title--letter-spacing));
    font-weight: var(--tw-font-weight, var(--text-title--font-weight));
  }
  .text-title\/6 {
    font-size: var(--text-title);
    line-height: calc(var(--spacing) * 6);
  }
}
```

## `theme-namespaces.default-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --default-border-width: 3px;
  --default-outline-width: 4px;
  --default-ring-width: 5px;
  --default-ring-color: red;
}
```

### Candidates

```text
border border-t border-x divide-x divide-y outline ring inset-ring
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities {
  :where(.divide-x > :not(:last-child)) {
    --tw-divide-x-reverse: 0;
    border-inline-style: var(--tw-border-style);
    border-inline-start-width: calc(3px * var(--tw-divide-x-reverse));
    border-inline-end-width: calc(3px * calc(1 - var(--tw-divide-x-reverse)));
  }
  :where(.divide-y > :not(:last-child)) {
    --tw-divide-y-reverse: 0;
    border-bottom-style: var(--tw-border-style);
    border-top-style: var(--tw-border-style);
    border-top-width: calc(3px * var(--tw-divide-y-reverse));
    border-bottom-width: calc(3px * calc(1 - var(--tw-divide-y-reverse)));
  }
  .border {
    border-style: var(--tw-border-style);
    border-width: 3px;
  }
  .border-x {
    border-inline-style: var(--tw-border-style);
    border-inline-width: 3px;
  }
  .border-t {
    border-top-style: var(--tw-border-style);
    border-top-width: 3px;
  }
  .ring {
    --tw-ring-shadow: var(--tw-ring-inset, ) 0 0 0 calc(5px + var(--tw-ring-offset-width)) var(--tw-ring-color, red);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .inset-ring {
    --tw-inset-ring-shadow: inset 0 0 0 1px var(--tw-inset-ring-color, currentcolor);
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .outline {
    outline-style: var(--tw-outline-style);
    outline-width: 4px;
  }
}
@property --tw-divide-x-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
}
@property --tw-border-style {
  syntax: "*";
  inherits: false;
  initial-value: solid;
}
@property --tw-divide-y-reverse {
  syntax: "*";
  inherits: false;
  initial-value: 0;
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
      --tw-divide-x-reverse: 0;
      --tw-border-style: solid;
      --tw-divide-y-reverse: 0;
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

## `theme-namespaces.bare-names`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --ease: linear;
  --animate: spin 1s;
}
```

### Candidates

```text
ease animate
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --ease: linear;
    --animate: spin 1s;
  }
}
@layer utilities {
  .animate {
    animation: var(--animate);
  }
  .ease {
    --tw-ease: var(--ease);
    transition-timing-function: var(--ease);
  }
}
@property --tw-ease {
  syntax: "*";
  inherits: false;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-ease: initial;
    }
  }
}
```

## `theme-namespaces.screen-widths`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --breakpoint-tablet: 50rem;
}
```

### Candidates

```text
max-w-screen-tablet max-w-screen-md
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --breakpoint-md: 48rem;
    --breakpoint-tablet: 50rem;
  }
}
@layer utilities {
  .max-w-screen-md {
    max-width: var(--breakpoint-md);
  }
  .max-w-screen-tablet {
    max-width: var(--breakpoint-tablet);
  }
}
```

## `theme-namespaces.narrow-resets`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --text-*: initial;
  --font-*: initial;
  --inset-*: initial;
  --spacing: initial;
}
```

### Candidates

```text
text-shadow-sm font-bold inset-shadow-sm p-px
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --font-weight-bold: 700;
  }
}
@layer utilities {
  .p-px {
    padding: 1px;
  }
  .font-bold {
    --tw-font-weight: var(--font-weight-bold);
    font-weight: var(--font-weight-bold);
  }
  .inset-shadow-sm {
    --tw-inset-shadow: inset 0 2px 4px var(--tw-inset-shadow-color, rgb(0 0 0 / 0.05));
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
  }
  .text-shadow-sm {
    text-shadow: 0px 1px 0px var(--tw-text-shadow-color, rgb(0 0 0 / 0.075)), 0px 1px 1px var(--tw-text-shadow-color, rgb(0 0 0 / 0.075)), 0px 2px 2px var(--tw-text-shadow-color, rgb(0 0 0 / 0.075));
  }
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
@property --tw-text-shadow-color {
  syntax: "*";
  inherits: false;
}
@property --tw-text-shadow-alpha {
  syntax: "<percentage>";
  inherits: false;
  initial-value: 100%;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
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
      --tw-text-shadow-color: initial;
      --tw-text-shadow-alpha: 100%;
    }
  }
}
```

## `theme-namespaces.static-utility-tokens`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --z-index-auto: 42;
  --order-first: 1;
  --grid-column-auto: 5;
  --grid-column-start-auto: 7;
  --grid-row-end-auto: 13;
  --line-clamp-none: 0;
  --transform-origin-top: 10px 20px;
  --perspective-origin-top: 10px 20px;
  --perspective-none: 400px;
  --list-style-type-none: disc;
  --list-style-image-none: linear-gradient(red, blue);
  --columns-auto: 3;
  --grid-auto-columns-auto: 2fr;
  --grid-template-columns-none: 200px 1fr;
  --radius-full: 99999px;
  --radius-none: 1px;
  --object-position-center: top left;
  --animate-none: bounce 1s infinite;
  --blur-none: 2px;
  --backdrop-blur-none: 2px;
  --transition-property-opacity: opacity;
  --transition-property-colors: transform;
  --ease-linear: steps(4);
  --leading-none: 2;
  --text-underline-offset-auto: 4px;
}
```

### Candidates

```text
z-auto order-first col-auto col-start-auto row-end-auto line-clamp-none origin-top perspective-origin-top perspective-none list-none list-image-none columns-auto auto-cols-auto grid-cols-none rounded-full rounded-s-none object-center animate-none blur-none backdrop-blur-none transition-opacity transition-colors ease-linear leading-none underline-offset-auto
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer theme {
  :root, :host {
    --default-transition-duration: 150ms;
    --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
    --z-index-auto: 42;
    --order-first: 1;
    --grid-column-auto: 5;
    --grid-column-start-auto: 7;
    --grid-row-end-auto: 13;
    --line-clamp-none: 0;
    --transform-origin-top: 10px 20px;
    --perspective-origin-top: 10px 20px;
    --perspective-none: 400px;
    --list-style-type-none: disc;
    --list-style-image-none: linear-gradient(red, blue);
    --columns-auto: 3;
    --grid-auto-columns-auto: 2fr;
    --grid-template-columns-none: 200px 1fr;
    --radius-full: 99999px;
    --radius-none: 1px;
    --object-position-center: top left;
    --animate-none: bounce 1s infinite;
    --blur-none: 2px;
    --backdrop-blur-none: 2px;
    --transition-property-opacity: opacity;
    --transition-property-colors: transform;
    --ease-linear: steps(4);
    --leading-none: 2;
    --text-underline-offset-auto: 4px;
  }
}
@layer utilities {
  .z-auto {
    z-index: var(--z-index-auto);
  }
  .order-first {
    order: var(--order-first);
  }
  .col-auto {
    grid-column: var(--grid-column-auto);
  }
  .col-start-auto {
    grid-column-start: var(--grid-column-start-auto);
  }
  .row-end-auto {
    grid-row-end: var(--grid-row-end-auto);
  }
  .line-clamp-none {
    overflow: hidden;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: var(--line-clamp-none);
  }
  .origin-top {
    transform-origin: var(--transform-origin-top);
  }
  .animate-none {
    animation: var(--animate-none);
  }
  .list-none {
    list-style-type: var(--list-style-type-none);
  }
  .list-image-none {
    list-style-image: var(--list-style-image-none);
  }
  .columns-auto {
    columns: var(--columns-auto);
  }
  .auto-cols-auto {
    grid-auto-columns: var(--grid-auto-columns-auto);
  }
  .grid-cols-none {
    grid-template-columns: var(--grid-template-columns-none);
  }
  .rounded-full {
    border-radius: var(--radius-full);
  }
  .rounded-s-none {
    border-start-start-radius: var(--radius-none);
    border-end-start-radius: var(--radius-none);
  }
  .object-center {
    object-position: var(--object-position-center);
  }
  .leading-none {
    --tw-leading: var(--leading-none);
    line-height: var(--leading-none);
  }
  .underline-offset-auto {
    text-underline-offset: var(--text-underline-offset-auto);
  }
  .blur-none {
    --tw-blur: blur(var(--blur-none));
    filter: var(--tw-blur, ) var(--tw-brightness, ) var(--tw-contrast, ) var(--tw-grayscale, ) var(--tw-hue-rotate, ) var(--tw-invert, ) var(--tw-saturate, ) var(--tw-sepia, ) var(--tw-drop-shadow, );
  }
  .backdrop-blur-none {
    --tw-backdrop-blur: blur(var(--backdrop-blur-none));
    -webkit-backdrop-filter: var(--tw-backdrop-blur, ) var(--tw-backdrop-brightness, ) var(--tw-backdrop-contrast, ) var(--tw-backdrop-grayscale, ) var(--tw-backdrop-hue-rotate, ) var(--tw-backdrop-invert, ) var(--tw-backdrop-opacity, ) var(--tw-backdrop-saturate, ) var(--tw-backdrop-sepia, );
    backdrop-filter: var(--tw-backdrop-blur, ) var(--tw-backdrop-brightness, ) var(--tw-backdrop-contrast, ) var(--tw-backdrop-grayscale, ) var(--tw-backdrop-hue-rotate, ) var(--tw-backdrop-invert, ) var(--tw-backdrop-opacity, ) var(--tw-backdrop-saturate, ) var(--tw-backdrop-sepia, );
  }
  .transition-colors {
    transition-property: var(--transition-property-colors);
    transition-timing-function: var(--tw-ease, var(--default-transition-timing-function));
    transition-duration: var(--tw-duration, var(--default-transition-duration));
  }
  .transition-opacity {
    transition-property: var(--transition-property-opacity);
    transition-timing-function: var(--tw-ease, var(--default-transition-timing-function));
    transition-duration: var(--tw-duration, var(--default-transition-duration));
  }
  .ease-linear {
    --tw-ease: var(--ease-linear);
    transition-timing-function: var(--ease-linear);
  }
  .perspective-none {
    perspective: var(--perspective-none);
  }
  .perspective-origin-top {
    perspective-origin: var(--perspective-origin-top);
    perspective: var(--perspective-origin-top);
  }
}
@property --tw-leading {
  syntax: "*";
  inherits: false;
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
@property --tw-backdrop-blur {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-brightness {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-contrast {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-grayscale {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-hue-rotate {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-invert {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-opacity {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-saturate {
  syntax: "*";
  inherits: false;
}
@property --tw-backdrop-sepia {
  syntax: "*";
  inherits: false;
}
@property --tw-ease {
  syntax: "*";
  inherits: false;
}
@keyframes bounce {
  0%, 100% {
    transform: translateY(-25%);
    animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
  }
  50% {
    transform: none;
    animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
  }
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-leading: initial;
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
      --tw-backdrop-blur: initial;
      --tw-backdrop-brightness: initial;
      --tw-backdrop-contrast: initial;
      --tw-backdrop-grayscale: initial;
      --tw-backdrop-hue-rotate: initial;
      --tw-backdrop-invert: initial;
      --tw-backdrop-opacity: initial;
      --tw-backdrop-saturate: initial;
      --tw-backdrop-sepia: initial;
      --tw-ease: initial;
    }
  }
}
```

## `theme-namespaces.missing-transition-defaults`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --default-transition-duration: initial;
  --default-transition-timing-function: initial;
}
```

### Candidates

```text
transition transition-all transition-colors
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .transition {
    transition-property: color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to, opacity, box-shadow, transform, translate, scale, rotate, filter, -webkit-backdrop-filter, backdrop-filter, display, content-visibility, overlay, pointer-events;
    transition-timing-function: var(--tw-ease, ease);
    transition-duration: var(--tw-duration, 0s);
  }
  .transition-all {
    transition-property: all;
    transition-timing-function: var(--tw-ease, ease);
    transition-duration: var(--tw-duration, 0s);
  }
  .transition-colors {
    transition-property: color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to;
    transition-timing-function: var(--tw-ease, ease);
    transition-duration: var(--tw-duration, 0s);
  }
}
```

## `theme-namespaces.container-breakpoint-units`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --breakpoint-*: initial;
  --breakpoint-a: 40rem;
  --breakpoint-b: 30px;
  --breakpoint-c: 48em;
  --breakpoint-d: 1600px;
}
```

### Candidates

```text
container
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .container {
    width: 100%;
    @media (width >= 48em) {
      max-width: 48em;
    }
    @media (width >= 30px) {
      max-width: 30px;
    }
    @media (width >= 1600px) {
      max-width: 1600px;
    }
    @media (width >= 40rem) {
      max-width: 40rem;
    }
  }
}
```
