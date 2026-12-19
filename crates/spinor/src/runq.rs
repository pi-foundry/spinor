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
