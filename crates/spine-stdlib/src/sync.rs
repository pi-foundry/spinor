//! Go's wait group and mutex, written in Spine itself on channels. Copies
//! of a `WaitGroup` or `Mutex` share the channel inside, so passing them to
//! spins works as it does in Go. Their fields are internal: use the
//! functions.

use spine::native::Library;

const PRELUDE: &str = r#"
// The count of spins still expected, and the channels of the spins that
// wait for it to reach 0. The channel holds the state between calls, so
// only one call at a time can change it.
struct WaitGroup {
    chan (int, list chan bool) state;
}

// A full channel means the mutex is held.
struct Mutex {
    chan bool held;
}

func wg_new() WaitGroup {
    chan (int, list chan bool) state = chan(1);
    list chan bool waiting;
    state <- (0, waiting);
    return WaitGroup{state: state};
}

func wg_add(wg WaitGroup, n int) {
    (int, list chan bool) st = <-wg.state;
    int count = st.0 + n;
    if (count < 0) {
        wg.state <- st;
        throw Error{area: "sync", msg: "wg_done was called more times than wg_add expected"};
    }
    list chan bool waiting = st.1;
    if (count == 0) {
        for (chan bool w in waiting) {
            w <- true;
        }
        list chan bool none;
        waiting = none;
    }
    wg.state <- (count, waiting);
    return;
}

func wg_done(wg WaitGroup) {
    wg_add(wg, -1);
    return;
}

func wg_wait(wg WaitGroup) {
    (int, list chan bool) st = <-wg.state;
    if (st.0 == 0) {
        wg.state <- st;
        return;
    }
    chan bool me = chan(1);
    wg.state <- (st.0, append(st.1, me));
    <-me;
    return;
}

func mutex_new() Mutex {
    chan bool held = chan(1);
    return Mutex{held: held};
}

func lock(m Mutex) {
    m.held <- true;
    return;
}

func unlock(m Mutex) {
    if (len(m.held) == 0) {
        throw Error{area: "sync", msg: "unlock of a mutex that is not locked"};
    }
    <-m.held;
    return;
}
"#;

pub fn add(lib: &mut Library) {
    lib.prelude(PRELUDE);
}
