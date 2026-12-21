# items

**items** — A dict's key and value pairs

## Description

```c
func items(d dict K V) list (K, V)
```

## Parameters

- `d`: The dict.

## Return values

A list of `(key, value)` tuples, in key order.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
dict string int ages = {"luis": 41, "ana": 30};
for ((string, int) p in items(ages)) {
    printf("%s is %d\n", p.0, p.1);
}
```

The above example will output:

```text
ana is 30
luis is 41
```

---

Part of [Collections](../collections.md).
