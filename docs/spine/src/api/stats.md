# Statistics

From the [statrs](https://crates.io/crates/statrs) and
[num-integer](https://crates.io/crates/num-integer) crates. The list
functions take a `list int` or a `list float` and return a `float`. They
throw an `Error` with area `"math"` for an empty list, rather than give
NaN.

## Functions

| Function | Description |
| --- | --- |
| [mean](stats/mean.md) | The average of a list of numbers |
| [median](stats/median.md) | The middle value |
| [variance](stats/variance.md) | The sample variance |
| [stddev](stats/stddev.md) | The sample standard deviation |
| [percentile](stats/percentile.md) | The value below which a percentage of the data falls |
| [gcd](stats/gcd.md) | Greatest common divisor |
| [lcm](stats/lcm.md) | Least common multiple |
