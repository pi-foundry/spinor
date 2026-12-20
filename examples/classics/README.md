# Classics

Problems from computer science textbooks, written in Spine. Each file
opens with where the problem comes from, what it teaches, and how spins
and channels change the usual solution. Every program runs in the test
suite, and its output is compared with the saved `.out` file next to it.

Run one with `spine examples/classics/dining_philosophers.spn`, or with
`--workers 1` for a fixed order.

## Concurrency

| Program | Problem | Source |
| --- | --- | --- |
| `dining_philosophers.spn` | Five philosophers, five forks: two cures for deadlock. | E.W. Dijkstra, 1965 exam exercise; named by Tony Hoare. Dijkstra, "Hierarchical ordering of sequential processes", *Acta Informatica* 1(2), 1971 (EWD310). |
| `dining_deadlock.spn` | The naive rule, deadlocking on purpose. | As above. |
| `producer_consumer.spn` | The bounded buffer, and a semaphore built from a channel. | E.W. Dijkstra, "Cooperating sequential processes", 1965 (EWD123), section 4.3. |
| `sleeping_barber.spn` | A barber who sleeps when the waiting room is empty. | EWD123, section 4.2. |
| `readers_writers.spn` | Many readers or one writer, with reader priority. | P.J. Courtois, F. Heymans and D.L. Parnas, "Concurrent Control with 'Readers' and 'Writers'", *Communications of the ACM* 14(10), 1971. |
| `cigarette_smokers.spn` | An agent, three smokers, and helpers in the style of Parnas. | S. Patil, MIT Project MAC, Computation Structures Group Memo 57, 1971; D.L. Parnas, *Communications of the ACM*, 1975. |
| `prime_sieve.spn` | A pipeline of filter spins that finds primes. | C.A.R. Hoare, "Communicating Sequential Processes", *Communications of the ACM* 21(8), 1978, section 6.1 (credited to David Giles; cites M.D. McIlroy, "Coroutines", 1968). |

## Algorithms

| Program | Problem | Source |
| --- | --- | --- |
| `euclid.spn` | Greatest common divisor, by subtraction and by remainders. | Euclid, *Elements*, Book VII, Propositions 1 and 2. |
| `eratosthenes.spn` | The real sieve, against trial division. | Credited to Eratosthenes by Nicomachus of Gerasa, *Introduction to Arithmetic*. |
| `hanoi.spn` | The Towers of Hanoi, and why 2^n - 1 moves is the least. | É. Lucas, as "N. Claus de Siam", 1883. |
| `quicksort.spn` | Hoare's partition, with a stack and with spins. | C.A.R. Hoare, *Communications of the ACM* 4(7), 1961, and *The Computer Journal* 5(1), 1962. |
| `game_of_life.spn` | A glider and a blinker, one spin per row. | M. Gardner, "Mathematical Games", *Scientific American* 223, October 1970. |

## Further reading

- E.W. Dijkstra's notes, including EWD123, EWD249 and EWD310, are kept by
  the E.W. Dijkstra Archive at the University of Texas at Austin.
- M.E. O'Neill, "The Genuine Sieve of Eratosthenes", *Journal of
  Functional Programming*: why the pipeline sieve is trial division.
- K.M. Chandy and J. Misra, "The Drinking Philosophers Problem", *ACM
  Transactions on Programming Languages and Systems*, 1984.
