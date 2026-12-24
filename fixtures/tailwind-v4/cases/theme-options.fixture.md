# Theme block options and keyframes

## `theme-options.keyframes`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme inline {
  --animate-inline: inline-frames 1s;
  @keyframes inline-frames {
    to {
      color: red;
    }
  }
}
@theme reference {
  --animate-reference: reference-frames 1s;
  @keyframes reference-frames {
    to {
      color: red;
    }
  }
}
@theme {
  @keyframes named-frames {
    to {
      color: red;
    }
  }
}
```

### Candidates

```text
animate-inline animate-reference animate-[named-frames_1s] flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .flex {
    display: flex;
  }
  .animate-\[named-frames_1s\] {
    animation: named-frames 1s;
  }
  .animate-inline {
    animation: inline-frames 1s;
  }
  .animate-reference {
    animation: var(--animate-reference, reference-frames 1s);
  }
}
@keyframes inline-frames {
  to {
    color: red;
  }
}
@keyframes reference-frames {
  to {
    color: red;
  }
}
@keyframes named-frames {
  to {
    color: red;
  }
}
```

## `theme-options.keyframes-in-authored-css`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme inline {
  --animate-inline: inline-frames 1s;
  @keyframes inline-frames {
    to {
      color: red;
    }
  }
}
@theme {
  @keyframes named-frames {
    to {
      color: red;
    }
  }
}

.applied {
  @apply animate-inline;
}

.named {
  animation: named-frames 1s;
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities;
.applied {
  animation: inline-frames 1s;
}
.named {
  animation: named-frames 1s;
}
@keyframes inline-frames {
  to {
    color: red;
  }
}
@keyframes named-frames {
  to {
    color: red;
  }
}
```

## `theme-options.static-inline`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme static inline {
  --color-brand: red;
  --color-linked: var(--linked);
}
```

### Candidates

```text
bg-brand text-brand/50 bg-linked flex
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-brand: red;
    --color-linked: var(--linked);
  }
}
@layer utilities {
  .flex {
    display: flex;
  }
  .bg-brand {
    background-color: red;
  }
  .bg-linked {
    background-color: var(--linked);
  }
  .text-brand\/50 {
    color: color-mix(in oklab, red 50%, transparent);
  }
}
```

## `theme-options.reference`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme reference {
  --color-brand: red;
  --color-linked: var(--linked);
}
@utility sized-* {
  width: --value(--measure-*);
}
@theme reference {
  --measure-a: 5px;
}
```

### Candidates

```text
bg-brand text-brand/50 bg-linked sized-a
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer utilities {
  .sized-a {
    width: var(--measure-a, 5px);
  }
  .bg-brand {
    background-color: var(--color-brand, red);
  }
  .bg-linked {
    background-color: var(--color-linked, var(--linked));
  }
  .text-brand\/50 {
    color: color-mix(in srgb, red 50%, transparent);
    @supports (color: color-mix(in lab, red, red)) {
      color: color-mix(in oklab, var(--color-brand, red) 50%, transparent);
    }
  }
}
```

## `theme-options.important-token`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --color-brand: red !important;
}
```

### Candidates

```text
bg-brand
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --color-brand: red;
  }
}
@layer utilities {
  .bg-brand {
    background-color: var(--color-brand);
  }
}
```

## `theme-options.escaped-wildcards`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --color-red: #f00;
  --text-md: 16px;
}
@theme {
  --color-\*: initial;
}
@theme {
  --color-green: #0f0;
}
```

### Candidates

```text
accent-red text-md accent-green
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --text-md: 16px;
    --color-green: #0f0;
  }
}
@layer utilities {
  .text-md {
    font-size: var(--text-md);
  }
  .accent-green {
    accent-color: var(--color-green);
  }
}
```

## `theme-options.keyframes-in-animation-lists`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@theme {
  --animate-test: 500ms both fade-in, 1000ms linear 500ms slide infinite;
  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }
  @keyframes slide {
    to {
      translate: 100%;
    }
  }
}
```

### Candidates

```text
animate-test
```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer theme {
  :root, :host {
    --animate-test: 500ms both fade-in, 1000ms linear 500ms slide infinite;
  }
}
@layer utilities {
  .animate-test {
    animation: var(--animate-test);
  }
}
@keyframes fade-in {
  from {
    opacity: 0;
  }
}
@keyframes slide {
  to {
    translate: 100%;
  }
}
```
