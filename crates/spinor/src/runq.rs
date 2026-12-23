//! The run queue: a FIFO plus a `runnext` slot, like a Go P's local queue.

use std::collections::VecDeque;

/// Runnable spins. `next` runs before anything in `queue`.
pub(crate) struct RunQueue<T> {
    next: Option<T>,
    queue: VecDeque<T>,
}

impl<T> RunQueue<T> {
    pub(crate) fn new() -> Self {
        RunQueue {
            next: None,
            queue: VecDeque::new(),
        }
    }

    /// Add to the back, behind everyone (a yield).
    pub(crate) fn push_back(&mut self, item: T) {
        self.queue.push_back(item);
    }

    /// Put in `runnext`, so it runs next. A spin already there is moved to
    /// the back of the queue, as in Go's `runqput(pp, gp, true)`.
    pub(crate) fn push_next(&mut self, item: T) {
        if let Some(old) = self.next.replace(item) {
            self.queue.push_back(old);
        }
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        self.next.take().or_else(|| self.queue.pop_front())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn len(&self) -> usize {
        self.queue.len() + usize::from(self.next.is_some())
    }

    /// The items in the order `pop` would return them.
    #[cfg(feature = "pause")]
    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.next.iter().chain(self.queue.iter())
    }

    /// Add items to the back, in order.
    pub(crate) fn extend(&mut self, items: impl IntoIterator<Item = T>) {
        self.queue.extend(items);
    }

    /// Take the older half of the queue for another worker (Go's
    /// `runqgrab`). The `next` slot is taken only when `take_next` is set
    /// and the queue is empty, because its owner will probably run it soon.
    pub(crate) fn steal_half(&mut self, take_next: bool) -> Vec<T> {
        let n = self.queue.len().div_ceil(2);
        if n > 0 {
            return self.queue.drain(..n).collect();
        }
        if take_next {
            return self.next.take().into_iter().collect();
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifo_without_next() {
        let mut q = RunQueue::new();
        q.push_back(1);
        q.push_back(2);
        assert_eq!(q.pop(), Some(1));
        assert_eq!(q.pop(), Some(2));
        assert_eq!(q.pop(), None);
    }

    #[test]
    fn next_runs_first() {
        let mut q = RunQueue::new();
        q.push_back(1);
        q.push_next(9);
        assert_eq!(q.len(), 2);
        assert_eq!(q.pop(), Some(9));
        assert_eq!(q.pop(), Some(1));
    }

    #[test]
    fn steal_takes_the_older_half_and_next_only_last() {
        let mut q = RunQueue::new();
        q.extend([1, 2, 3]);
        q.push_next(9);
        assert_eq!(q.steal_half(false), vec![1, 2]);
        assert_eq!(q.steal_half(false), vec![3]);
        assert_eq!(q.steal_half(false), Vec::<i32>::new());
        assert_eq!(q.steal_half(true), vec![9]);
        assert_eq!(q.pop(), None);
    }

    #[test]
    fn new_next_kicks_old_next_to_the_back() {
        let mut q = RunQueue::new();
        q.push_back(1);
        q.push_next(2);
        q.push_next(3);
        assert_eq!(q.pop(), Some(3));
        assert_eq!(q.pop(), Some(1));
        assert_eq!(q.pop(), Some(2));
    }
}
