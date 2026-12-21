# duration_text

**duration_text** — A length of time as short text

## Description

```c
func duration_text(ms int) string
```

For logs and pages. It counts hours, not days, since days vary in length.

## Parameters

- `ms`: A length of time in milliseconds; negative for the past.

## Return values

Text such as `1h 2m 3s 500ms`, or `1s 500ms ago` for a negative length.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(duration_text(3723500));
print(duration_text(0));
print(duration_text(-1500));
```

The above example will output:

```text
1h 2m 3s 500ms
0s
1s 500ms ago
```

---

Part of [Time zones and RFC 3339](../time.md).
