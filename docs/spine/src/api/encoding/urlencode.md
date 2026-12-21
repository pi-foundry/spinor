# urlencode

**urlencode** — Encode text for a URL query or a form

## Description

```c
func urlencode(s string) string
```

Works as PHP's `urlencode`: a space becomes `+`, and every byte except letters, digits and `-_.` becomes `%XX`.

## Parameters

- `s`: The text.

## Return values

The encoded text.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
string q = "fish & chips";
print("https://example.com/search?q=" + urlencode(q));
```

The above example will output:

```text
https://example.com/search?q=fish+%26+chips
```

---

Part of [URLs, base64 and hashes](../encoding.md).
