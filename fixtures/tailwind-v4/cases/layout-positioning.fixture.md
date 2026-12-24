# Positioning, box model, overflow, and object layout

## `layout.positioning-and-box-model`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
relative absolute sticky inset-0 top-4 -left-px z-10 z-[100] isolate overflow-hidden overflow-x-auto object-cover aspect-video box-border box-decoration-clone float-end clear-both
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --spacing: 0.25rem;
    --aspect-video: 16 / 9;
  }
}
@layer utilities {
  .absolute {
    position: absolute;
  }
  .relative {
    position: relative;
  }
  .sticky {
    position: sticky;
  }
  .inset-0 {
    inset: 0px;
  }
  .top-4 {
    top: calc(var(--spacing) * 4);
  }
  .-left-px {
    left: -1px;
  }
  .isolate {
    isolation: isolate;
  }
  .z-10 {
    z-index: 10;
  }
  .z-\[100\] {
    z-index: 100;
  }
  .float-end {
    float: inline-end;
  }
  .clear-both {
    clear: both;
  }
  .box-border {
    box-sizing: border-box;
  }
  .aspect-video {
    aspect-ratio: var(--aspect-video);
  }
  .overflow-hidden {
    overflow: hidden;
  }
  .overflow-x-auto {
    overflow-x: auto;
  }
  .box-decoration-clone {
    -webkit-box-decoration-break: clone;
    box-decoration-break: clone;
  }
  .object-cover {
    object-fit: cover;
  }
}
```

## `layout.inset-and-overflow-property-interactions`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
inset-40 inset-x-20 left-10 overflow-hidden overflow-x-auto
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
  .inset-40 {
    inset: calc(var(--spacing) * 40);
  }
  .inset-x-20 {
    inset-inline: calc(var(--spacing) * 20);
  }
  .left-10 {
    left: calc(var(--spacing) * 10);
  }
  .overflow-hidden {
    overflow: hidden;
  }
  .overflow-x-auto {
    overflow-x: auto;
  }
}
```

## `layout.negative-zero`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);
```

### Candidates

```text
m-0 -m-0 -mt-0 -mx-0 -inset-0 -inset-x-0 -top-0 -left-0 -scroll-m-0 -scroll-mt-0 -indent-0 -translate-x-0
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities {
  .-inset-0 {
    inset: 0px;
  }
  .-inset-x-0 {
    inset-inline: 0px;
  }
  .-top-0 {
    top: 0px;
  }
  .-left-0 {
    left: 0px;
  }
  .-m-0 {
    margin: 0px;
  }
  .m-0 {
    margin: 0px;
  }
  .-mx-0 {
    margin-inline: 0px;
  }
  .-mt-0 {
    margin-top: 0px;
  }
  .-translate-x-0 {
    --tw-translate-x: 0px;
    translate: var(--tw-translate-x) var(--tw-translate-y);
  }
  .-scroll-m-0 {
    scroll-margin: 0px;
  }
  .-scroll-mt-0 {
    scroll-margin-top: 0px;
  }
  .-indent-0 {
    text-indent: 0px;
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
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    *, ::before, ::after, ::backdrop {
      --tw-translate-x: 0;
      --tw-translate-y: 0;
      --tw-translate-z: 0;
    }
  }
}
```
