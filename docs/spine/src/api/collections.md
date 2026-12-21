# Collections

Picked from Python, on top of the built-ins `len`, `append`, `has` and
`delete`. `insert`, `pop`, `sort`, `sort_by` and `reverse` change a list
variable (or a field or element) in place; the rest return new values.
`map`, `filter`, `reduce`, `sort_by`, `any` and `all` take a function
value, usually a `func` literal (see [Built-ins](builtins.md)). Dicts and sets
keep their keys in sorted order. Functions that need an element throw an
`Error` with area `"list"` on an empty list.

## Functions

| Function | Description |
| --- | --- |
| [insert](collections/insert.md) | Put an element at a position, in place |
| [pop](collections/pop.md) | Remove and return the last element, in place |
| [sort](collections/sort.md) | Sort a list in place |
| [reverse](collections/reverse.md) | Reverse a list in place |
| [index_of](collections/index_of.md) | The position of an element |
| [count](collections/count.md) | How many times an element appears |
| [slice](collections/slice.md) | Part of a list |
| [sum](collections/sum.md) | The total of a list of numbers |
| [min](collections/min.md) | The smallest element |
| [max](collections/max.md) | The largest element |
| [range](collections/range.md) | A list of consecutive ints |
| [get](collections/get.md) | A dict value, or a default |
| [keys](collections/keys.md) | A dict's keys |
| [values](collections/values.md) | A dict's values |
| [items](collections/items.md) | A dict's key and value pairs |
| [set_union](collections/set_union.md) | Elements in either set |
| [set_inter](collections/set_inter.md) | Elements in both sets |
| [set_diff](collections/set_diff.md) | Elements in the first set only |
| [map](collections/map.md) | Apply a function to each element |
| [filter](collections/filter.md) | The elements a test keeps |
| [reduce](collections/reduce.md) | Fold a list into one value |
| [sort_by](collections/sort_by.md) | Sort a list in place with a comparison function |
| [any](collections/any.md) | Whether a test holds for some element |
| [all](collections/all.md) | Whether a test holds for every element |
