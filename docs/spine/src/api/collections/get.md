# get

**get** — A dict value, or a default

## Description

```c
func get(d dict K V, key K, default V) V
```

Reading `d[key]` for a missing key throws; `get` gives `default` instead, as Python's `dict.get` does.

## Parameters

- `d`: The dict.
- `key`: The key to look up.
- `default`: What to return when the key is missing.

## Return values

The value for `key`, or `default`.

## Errors

None: this function does not throw.

## Examples

**Example #1: Counting words**

```c
dict string int counts = {};
for (string w in explode(" ", "a b a c a")) {
    counts[w] = get(counts, w, 0) + 1;
}
print(counts);
```

The above example will output:

```text
{"a": 3, "b": 1, "c": 1}
```

---

Part of [Collections](../collections.md).
