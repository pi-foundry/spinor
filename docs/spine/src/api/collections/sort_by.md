# sort_by

**sort_by** — Sort a list in place with a comparison function

## Description

```c
func sort_by(xs &list T, less func(T, T) bool)
```

Sorts by `less(a, b)`, which says whether `a` comes before `b`. The sort is
stable: elements that are equal by `less` keep their order, so sorting by
one field after another works.

## Parameters

- `xs`: A list variable, field or element; it changes.
- `less`: A function of two elements that gives `true` when the first comes first.

## Return values

Nothing.

## Errors

Whatever `less` throws goes on to the caller unchanged, and the list is left as it was.

## Examples

**Example #1: Sorting structs by a field**

```c
struct Person {
    string name;
    int age;
}

func main() {
    list Person people = [Person{name: "luis", age: 41}, Person{name: "ana", age: 30},
                          Person{name: "eva", age: 30}];
    sort_by(people, func (a Person, b Person) bool { return a.age < b.age; });
    for (Person p in people) {
        print(p.name, p.age);
    }
    return;
}
```

The above example will output:

```text
ana 30
eva 30
luis 41
```

---

Part of [Collections](../collections.md).
