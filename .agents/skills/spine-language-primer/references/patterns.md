# Spine patterns

Each program below is complete and runs as shown. Copy the part you need.

## Wait for N spins

Spine has no wait group. Give each spin a channel to report on, then
receive once per spin.

```c
func work(id int, done chan int) {
    sleep(10 * id);
    print("worker", id, "finished");
    done <- id;
    return;
}

func main() {
    chan int done = chan(0);
    int n = 3;
    int i = 1;
    while (i <= n) {
        spin work(i, done);
        i = i + 1;
    }
    i = 0;
    while (i < n) {
        <-done;
        i = i + 1;
    }
    print("all done");
    return;
}
```

`<-done;` on its own line receives and drops the value.

## Fan-in: many senders, one receiver

When several spins send on one channel, nobody can call `close` safely
until all of them are finished. Count the values instead.

```c
func produce(name string, count int, out chan string) {
    int i = 0;
    while (i < count) {
        out <- name;
        i = i + 1;
    }
    return;
}

func main() {
    chan string out = chan(0);
    spin produce("a", 2, out);
    spin produce("b", 3, out);
    int got = 0;
    while (got < 5) {
        print("from", <-out);
        got = got + 1;
    }
    return;
}
```

## Pipeline with close

One sender per channel, so the sender closes it when it is done, and the
receiver loops with `recv`.

```c
func numbers(n int, out chan int) {
    int i = 1;
    while (i <= n) {
        out <- i;
        i = i + 1;
    }
    close(out);
    return;
}

func double(input chan int, out chan int) {
    int v;
    while (recv(input, v)) {
        out <- v * 2;
    }
    close(out);
    return;
}

func main() {
    chan int a = chan(2);
    chan int b = chan(2);
    spin numbers(4, a);
    spin double(a, b);
    int v;
    while (recv(b, v)) {
        print(v);
    }
    return;
}
```

## Worker pool

Several workers read jobs from one channel and write results to another.
`main` closes the jobs channel, and counts results.

```c
struct Result {
    int job;
    int square;
}

func worker(jobs chan int, results chan Result) {
    int j;
    while (recv(jobs, j)) {
        results <- Result{job: j, square: j * j};
    }
    return;
}

func main() {
    chan int jobs = chan(10);
    chan Result results = chan(10);
    int w = 0;
    while (w < 3) {
        spin worker(jobs, results);
        w = w + 1;
    }
    int j = 1;
    while (j <= 6) {
        jobs <- j;
        j = j + 1;
    }
    close(jobs);
    int total = 0;
    int k = 0;
    while (k < 6) {
        Result r = <-results;
        total = total + r.square;
        k = k + 1;
    }
    print("total", total);
    return;
}
```

Output: `total 91` (the order the jobs finish in varies, the total does
not).

## Request and reply

Send a channel inside a struct, so the server knows where to answer. A
struct with a `chan` field has no zero value, so always build it with a
literal.

```c
struct Request {
    int n;
    chan int reply;
}

func server(requests chan Request) {
    Request r = Request{n: 0, reply: chan(0)};
    while (recv(requests, r)) {
        r.reply <- r.n * 10;
    }
    return;
}

func main() {
    chan Request requests = chan(0);
    spin server(requests);
    chan int reply = chan(0);
    requests <- Request{n: 4, reply: reply};
    print("answer", <-reply);
    close(requests);
    return;
}
```

## A done channel to stop a loop

Without `select`, a spin cannot wait on two channels at once. Give the
looping spin a way to finish on its own, then tell the other side.

```c
func ticker(times int, done chan bool) {
    int i = 0;
    while (i < times) {
        print("tick", i);
        sleep(5);
        i = i + 1;
    }
    done <- true;
    return;
}

func main() {
    chan bool done = chan(0);
    spin ticker(3, done);
    <-done;
    print("stopped");
    return;
}
```

## Copies, not references

```c
struct Counter { int n; }

func bump(c Counter) Counter {
    c.n = c.n + 1;      // changes the copy only
    return c;
}

func main() {
    Counter a = Counter{n: 1};
    Counter b = bump(a);
    print(a.n, b.n);    // 1 2
    return;
}
```

To share changing state between spins, keep it in one spin and talk to
that spin over channels, as in "Request and reply".
