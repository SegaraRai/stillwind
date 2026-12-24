# Custom utility definitions

## `custom-utilities.unterminated-declarations`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility pair { color: red }
@utility pair { background: blue }
@utility size-pair-* { width: --value([length]) }
@utility size-pair-* { height: --value([length]) }
```

### Candidates

```text
pair hover:pair size-pair-[4px]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .size-pair-\[4px\] {
    height: 4px;
    width: 4px;
  }
  .pair {
    color: red;
    background: blue;
  }
  @media (hover: hover) {
    .hover\:pair:hover {
      color: red;
      background: blue;
    }
  }
}
```

## `custom-utilities.optional-modifier`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility copy-* {
  font-size: --value(--text-*, [length]);
  line-height: --modifier(--leading-*, [length], [*]);
}
@utility count-* {
  tab-size: --value(integer);
  opacity: calc(--modifier(integer) * 1%);
}
```

### Candidates

```text
copy-sm copy-sm/tight copy-[3px]/[4px] count-4 count-4/50 hover:count-4
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --text-sm: 0.875rem;
    --leading-tight: 1.25;
  }
}
@layer utilities {
  .copy-\[3px\]\/\[4px\] {
    font-size: 3px;
    line-height: 4px;
  }
  .copy-sm\/tight {
    font-size: var(--text-sm);
    line-height: var(--leading-tight);
  }
  .copy-sm {
    font-size: var(--text-sm);
  }
  .count-4\/50 {
    tab-size: 4;
    opacity: calc(50 * 1%);
  }
  .count-4 {
    tab-size: 4;
  }
  @media (hover: hover) {
    .hover\:count-4:hover {
      tab-size: 4;
    }
  }
}
```

## `custom-utilities.default-values`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility tabs-* {
  tab-size: --value(integer, --default(4));
}
@utility gap-token-* {
  gap: --value([length], --default(--theme(--spacing)));
}
@utility order-pair-* {
  order: --value(integer);
  z-index: --modifier(integer, --default(9));
}
```

### Candidates

```text
tabs tabs-2 hover:tabs gap-token gap-token-[3px] order-pair-4 order-pair-4/5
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
  .order-pair-4 {
    order: 4;
    z-index: 9;
  }
  .order-pair-4\/5 {
    order: 4;
    z-index: 5;
  }
  .gap-token {
    gap: var(--spacing);
  }
  .gap-token-\[3px\] {
    gap: 3px;
  }
  .tabs {
    tab-size: 4;
  }
  .tabs-2 {
    tab-size: 2;
  }
  @media (hover: hover) {
    .hover\:tabs:hover {
      tab-size: 4;
    }
  }
}
```

## `custom-utilities.value-types`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility ratio-* {
  aspect-ratio: --value(ratio, [ratio]);
}
@utility vector-* {
  scale: --value([vector]);
}
@utility family-* {
  font-family: --value([generic-name]);
}
@utility type-* {
  font-size: --value([absolute-size], [relative-size]);
}
@utility any-* {
  --any: --value([*]);
}
@utility spaced-* {
  width: --value( integer , [ length ] );
}
```

### Candidates

```text
ratio-4/3 ratio-[4/3] vector-[1_2_3] family-[serif] type-[large] type-[larger] any-[a] any-(--a) any-(custom:--a) spaced-[4px]
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .ratio-4\/3 {
    aspect-ratio: 4 / 3;
  }
  .ratio-\[4\/3\] {
    aspect-ratio: 4/3;
  }
  .spaced-\[4px\] {
    width: 4px;
  }
  .vector-\[1_2_3\] {
    scale: 1 2 3;
  }
  .family-\[serif\] {
    font-family: serif;
  }
  .type-\[large\] {
    font-size: large;
  }
  .type-\[larger\] {
    font-size: larger;
  }
  .any-\(--a\) {
    --any: var(--a);
  }
  .any-\(custom\:--a\) {
    --any: var(--a);
  }
  .any-\[a\] {
    --any: a;
  }
}
```

## `custom-utilities.builtin-names`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility shadow-lg {
  box-shadow: none;
}
@utility p-4 {
  padding: 3px;
}
@utility text-sm {
  color: red;
}
@utility bg-red-500 {
  outline: none;
}
```

### Candidates

```text
shadow-lg p-4 text-sm hover:text-sm bg-red-500 p-5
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
    --text-sm--line-height: calc(1.25 / 0.875);
  }
}
@layer utilities {
  .bg-red-500 {
    background-color: var(--color-red-500);
  }
  .p-4 {
    padding: 3px;
    padding: calc(var(--spacing) * 4);
  }
  .p-5 {
    padding: calc(var(--spacing) * 5);
  }
  .text-sm {
    font-size: var(--text-sm);
    line-height: var(--tw-leading, var(--text-sm--line-height));
    color: red;
  }
  .shadow-lg {
    --tw-shadow: 0 10px 15px -3px var(--tw-shadow-color, rgb(0 0 0 / 0.1)), 0 4px 6px -4px var(--tw-shadow-color, rgb(0 0 0 / 0.1));
    box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow), var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow);
    box-shadow: none;
  }
  .bg-red-500 {
    outline: none;
  }
  @media (hover: hover) {
    .hover\:text-sm:hover {
      font-size: var(--text-sm);
      line-height: var(--tw-leading, var(--text-sm--line-height));
      color: red;
    }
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
    }
  }
}
```

## `custom-utilities.escaped-wildcards`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --example-a: 8;
}
@utility example-* {
  --resolved: --value(--example-\*);
}
@utility any-* {
  --resolved: --value([\*]);
}
```

### Candidates

```text
example-a any-[76] any-(--x)
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --example-a: 8;
  }
}
@layer utilities {
  .any-\(--x\) {
    --resolved: var(--x);
  }
  .any-\[76\] {
    --resolved: 76;
  }
  .example-a {
    --resolved: var(--example-a);
  }
}
```

## `custom-utilities.default-with-modifier`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility example-* {
  --resolved-value: --value(integer, --default(4));
  --resolved-modifier: --modifier(integer);
}
```

### Candidates

```text
example example-3 example-3/2
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .example-3\/2 {
    --resolved-value: 3;
    --resolved-modifier: 2;
  }
  .example {
    --resolved-value: 4;
  }
  .example-3 {
    --resolved-value: 3;
  }
}
```

## `custom-utilities.without-value`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility example-* {
  --resolved-value: 4;
}
```

### Candidates

```text
example-foo
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
```

## `custom-utilities.token-sub-properties`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility example-* {
  font-size: --value(--text);
  line-height: --value(--text-* --line-height);
  line-height: --modifier(number);
}

@utility short-* {
  font-size: --value(--text);
  line-height: --value(--text --line-height);
}
```

### Candidates

```text
example-xs example-xs/6 short-xs
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --text-xs: 0.75rem;
    --text-xs--line-height: calc(1 / 0.75);
  }
}
@layer utilities {
  .example-xs\/6 {
    font-size: var(--text-xs);
    line-height: var(--text-xs--line-height);
    line-height: 6;
  }
  .example-xs {
    font-size: var(--text-xs);
    line-height: var(--text-xs--line-height);
  }
  .short-xs {
    font-size: var(--text-xs);
    line-height: var(--text-xs--line-height);
  }
}
```

## `custom-utilities.ratio-beside-number`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@utility example-* {
  --value-as-number: --value(number);
  --value-as-ratio: --value(ratio);
}
```

### Candidates

```text
example-2/3 example-1.2/3 example-2
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .example-2 {
    --value-as-number: 2;
  }
  .example-2\/3 {
    --value-as-ratio: 2 / 3;
  }
}
```
