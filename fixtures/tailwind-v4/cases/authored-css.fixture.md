# Authored CSS outside definitions

## `authored-css.registered-property`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@property --brand {
  syntax: "<color>";
  inherits: true;
  initial-value: red;
}
@property --offset {
  syntax: "<length>";
  inherits: false;
  initial-value: 0px;
}
@property --unset {
  syntax: "*";
  inherits: false;
}
```

### Candidates

```text

```

### Expected CSS

```css
/*! tailwindcss v4.3.5 | MIT License | https://tailwindcss.com */
@layer properties;
@layer utilities;
@property --brand {
  syntax: "<color>";
  inherits: true;
  initial-value: red;
}
@property --offset {
  syntax: "<length>";
  inherits: false;
  initial-value: 0px;
}
@property --unset {
  syntax: "*";
  inherits: false;
}
@layer properties {
  @supports ((-webkit-hyphens: none) and (not (margin-trim: block))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b)))) {
    :root, :host {
      --brand: red;
    }
    *, ::before, ::after, ::backdrop {
      --offset: 0px;
      --unset: initial;
    }
  }
}
```

## `authored-css.apply-mixin`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

.a {
  @apply --mixin;
  color: red;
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
  @apply --mixin;
  color: red;
}
```

## `authored-css.apply-in-page`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

@page {
  @apply m-4;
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
@page {
  margin: calc(var(--spacing) * 4);
}
```

## `authored-css.apply-mixin-lists`

### Input CSS

```css
@import "tailwindcss/theme" layer(theme);
@import "tailwindcss/utilities" layer(utilities);

.a {
  @apply --one --two;
  @apply --one() --two();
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
  @apply --one --two;
  @apply --one() --two();
}
```
