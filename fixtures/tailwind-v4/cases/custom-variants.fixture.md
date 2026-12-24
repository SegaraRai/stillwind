# Custom variant definitions

## `custom-variants.nested-variants`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant focused (&:focus);
@custom-variant wide {
  @variant md {
    @slot;
  }
}
@custom-variant wide-hover {
  @variant md {
    &:hover {
      @slot;
    }
  }
}
@custom-variant stacked {
  @variant md:hover {
    @slot;
  }
}
@custom-variant interactive {
  @variant hover, focus {
    @slot;
  }
}
@custom-variant either {
  @variant hover {
    @slot;
  }
  @variant focused {
    @slot;
  }
}
@custom-variant range {
  @variant md {
    @variant max-lg {
      @slot;
    }
  }
}
@custom-variant pressed {
  &:active {
    @variant md {
      @slot;
    }
  }
}
@custom-variant forward {
  @variant later {
    @slot;
  }
}
@custom-variant arbitrary {
  @variant data-[state=open] {
    @slot;
  }
}
@custom-variant later (&:disabled);
```

### Candidates

```text
wide:flex wide-hover:flex group-wide-hover:flex stacked:flex interactive:flex either:flex range:flex pressed:flex forward:flex arbitrary:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  @media (width >= 48rem) {
    :is(:where(.group):hover .group-wide-hover\:flex) {
      display: flex;
    }
    .wide\:flex {
      display: flex;
    }
    .wide-hover\:flex:hover {
      display: flex;
    }
    @media (hover: hover) {
      .stacked\:flex:hover {
        display: flex;
      }
    }
  }
  @media (hover: hover) {
    .interactive\:flex:hover {
      display: flex;
    }
  }
  .interactive\:flex:focus {
    display: flex;
  }
  @media (hover: hover) {
    .either\:flex:hover {
      display: flex;
    }
  }
  .either\:flex:focus {
    display: flex;
  }
  @media (width >= 48rem) {
    @media (width < 64rem) {
      .range\:flex {
        display: flex;
      }
    }
    .pressed\:flex:active {
      display: flex;
    }
  }
  .forward\:flex:disabled {
    display: flex;
  }
  .arbitrary\:flex[data-state="open"] {
    display: flex;
  }
}
```

## `custom-variants.nested-variant-override`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant dark (&:where(.dark, .dark *));
@custom-variant dark-hover {
  @variant dark {
    &:hover {
      @slot;
    }
  }
}
```

### Candidates

```text
dark-hover:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .dark-hover\:flex:where(.dark, .dark *):hover {
    display: flex;
  }
}
```

## `custom-variants.mixed-lists`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant hover-print (&:hover, @media print);
@custom-variant outputs (@media print, @media screen);
@custom-variant print-hover (@media print, &:hover, &:focus);
```

### Candidates

```text
hover-print:flex outputs:flex print-hover:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .hover-print\:flex:hover {
    display: flex;
  }
  @media print {
    .hover-print\:flex {
      display: flex;
    }
    .outputs\:flex {
      display: flex;
    }
  }
  @media screen {
    .outputs\:flex {
      display: flex;
    }
  }
  .print-hover\:flex:hover, .print-hover\:flex:focus {
    display: flex;
  }
  @media print {
    .print-hover\:flex {
      display: flex;
    }
  }
}
```

## `custom-variants.media-query-list`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant outputs (@media print, screen);
```

### Candidates

```text
outputs:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .outputs\:flex screen {
    display: flex;
  }
  @media print {
    .outputs\:flex {
      display: flex;
    }
  }
}
```

## `custom-variants.layers-and-slots`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant layered (@layer inner);
@custom-variant layered-hover {
  @layer inner {
    &:hover {
      @slot;
    }
  }
}
@custom-variant with-hover {
  @slot;
  &:hover {
    @slot;
  }
}
@custom-variant hover-focus {
  &:hover {
    @slot;
    &:focus {
      @slot;
    }
  }
}
@custom-variant declared {
  @media print {
    color: red;
    @slot;
  }
}
```

### Candidates

```text
layered:flex layered-hover:flex with-hover:flex hover-focus:flex declared:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  @layer inner {
    .layered\:flex {
      display: flex;
    }
    .layered-hover\:flex:hover {
      display: flex;
    }
  }
  .with-hover\:flex {
    display: flex;
    &:hover {
      display: flex;
    }
  }
  .hover-focus\:flex:hover {
    display: flex;
    &:focus {
      display: flex;
    }
  }
  @media print {
    .declared\:flex {
      color: red;
      display: flex;
    }
  }
}
```

## `custom-variants.ancestor-selectors`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant dark (.dark &);
@custom-variant direct (.parent > &);
```

### Candidates

```text
dark:flex group-dark:flex group-dark/menu:flex peer-dark:flex in-dark:flex has-dark:flex group-direct:flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  :is(.dark :where(.group) .group-dark\:flex) {
    display: flex;
  }
  :is(.dark :where(.group\/menu) .group-dark\/menu\:flex) {
    display: flex;
  }
  :is(.parent > :where(.group) .group-direct\:flex) {
    display: flex;
  }
  :is(.dark :where(.peer) ~ .peer-dark\:flex) {
    display: flex;
  }
  :where(.dark *) .in-dark\:flex {
    display: flex;
  }
  .has-dark\:flex:has(.dark *) {
    display: flex;
  }
  .dark .dark\:flex {
    display: flex;
  }
}
```

## `custom-variants.blocks-outside-rules`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@variant dark {
  :root {
    --surface: black;
  }
}

@layer base {
  @variant md, print {
    .a {
      color: red;
    }
  }
}

@media screen {
  @variant dark:md {
    .b {
      color: red;
    }
  }
}

@variant hover {
  .c {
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
@media (prefers-color-scheme: dark) {
  :root {
    --surface: black;
  }
}
@layer base {
  @media (width >= 48rem) {
    .a {
      color: red;
    }
  }
  @media print {
    .a {
      color: red;
    }
  }
}
@media screen {
  @media (prefers-color-scheme: dark) {
    @media (width >= 48rem) {
      .b {
        color: red;
      }
    }
  }
}
@media (hover: hover) {
  :scope:hover .c {
    color: red;
  }
}
```

## `custom-variants.selector-list-stacking`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant cant-hover (&:not(:hover), &:not(:active));
```

### Candidates

```text
cant-hover:focus:underline focus:cant-hover:underline
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  :is(.cant-hover\:focus\:underline:not(:hover), .cant-hover\:focus\:underline:not(:active)):focus {
    text-decoration-line: underline;
  }
  .focus\:cant-hover\:underline:focus:not(:hover), .focus\:cant-hover\:underline:focus:not(:active) {
    text-decoration-line: underline;
  }
}
```

## `custom-variants.declarations-beside-nested-rules`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@custom-variant custom-before {
  & {
    --has-before: 1;
    &::before {
      @slot;
    }
  }
}
@custom-variant oriented {
  @media (orientation: landscape) {
    @media screen {
      @slot;
    }
    @media print {
      display: none;
    }
  }
}
```

### Candidates

```text
custom-before:underline oriented:underline
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .custom-before\:underline {
    --has-before: 1;
  }
  .custom-before\:underline::before {
    text-decoration-line: underline;
  }
  @media (orientation: landscape) {
    @media screen {
      .oriented\:underline {
        text-decoration-line: underline;
      }
    }
    @media print {
      .oriented\:underline {
        display: none;
      }
    }
  }
}
```
