# local_zone

**local_zone** — The machine's time zone

## Description

```c
func local_zone() string
```

## Parameters

This function has no parameters.

## Return values

The IANA name of the machine's zone, such as `America/Lima`, or `UTC`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
string zone = local_zone();
print(len(zone) > 0);
```

The above example will output:

```text
true
```

---

Part of [Time zones and RFC 3339](../time.md).
