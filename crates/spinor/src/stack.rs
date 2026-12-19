//! Spin stacks: one `mmap` region per stack, with a guard page below.
//!
//! Go starts goroutines on 2 KB stacks and grows them by copying, which
//! needs the compiler's stack maps to fix pointers. Rust has no such maps,
//! so a spin's stack never moves. Instead we reserve a large region and let
//! the OS back only the pages that are touched. The lowest page has no
//! access rights, so an overflow faults instead of corrupting memory.

use std::io;
use std::ptr;

/// A mapped stack. The memory is unmapped on drop.
pub(crate) struct Stack {
    base: *mut libc::c_void,
    total: usize,
    guard: usize,
}

// SAFETY: a `Stack` owns its mapping; moving it to another thread is fine.
// Spins (and their stacks) migrate between worker threads.
unsafe impl Send for Stack {}

impl Stack {
    /// Map a stack with at least `size` usable bytes and one guard page.
    pub(crate) fn new(size: usize) -> io::Result<Stack> {
        let page = page_size();
        let usable = size.max(page).div_ceil(page) * page;
        let total = usable + page;

        #[cfg(target_os = "linux")]
        let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE | libc::MAP_STACK;
        #[cfg(not(target_os = "linux"))]
        let flags = libc::MAP_PRIVATE | libc::MAP_ANON;

        // SAFETY: an anonymous private mapping with no address hint.
        let base = unsafe {
            libc::mmap(
                ptr::null_mut(),
                total,
                libc::PROT_READ | libc::PROT_WRITE,
                flags,
                -1,
                0,
            )
        };
        if base == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `base` is the start of the mapping we just made, `page` <= `total`.
        if unsafe { libc::mprotect(base, page, libc::PROT_NONE) } != 0 {
            let err = io::Error::last_os_error();
            // SAFETY: unmapping exactly what we mapped.
            unsafe { libc::munmap(base, total) };
            return Err(err);
        }
        Ok(Stack {
            base,
            total,
            guard: page,
        })
    }

    /// Highest address of the stack (stacks grow down).
    pub(crate) fn top(&self) -> usize {
        self.base as usize + self.total
    }

    /// Usable bytes, not counting the guard page.
    pub(crate) fn usable(&self) -> usize {
        self.total - self.guard
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        // SAFETY: unmapping exactly what `new` mapped. No spin runs on it.
        unsafe { libc::munmap(self.base, self.total) };
    }
}

/// Finished stacks kept for reuse, like Go's `gFree` lists.
pub(crate) struct StackPool {
    free: Vec<Stack>,
    max_free: usize,
}

impl StackPool {
    pub(crate) fn new(max_free: usize) -> StackPool {
        StackPool {
            free: Vec::new(),
            max_free,
        }
    }

    pub(crate) fn take(&mut self) -> Option<Stack> {
        self.free.pop()
    }

    /// Keep `stack` for reuse, or hand it back when the pool is full.
    pub(crate) fn give(&mut self, stack: Stack) -> Option<Stack> {
        if self.free.len() < self.max_free {
            self.free.push(stack);
            None
        } else {
            Some(stack)
        }
    }

    pub(crate) fn drain(&mut self) -> impl Iterator<Item = Stack> + '_ {
        self.free.drain(..)
    }
}

fn page_size() -> usize {
    // SAFETY: sysconf has no preconditions.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if size > 0 { size as usize } else { 4096 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_up_to_whole_pages() {
        let stack = Stack::new(1000).unwrap();
        assert_eq!(stack.usable() % page_size(), 0);
        assert!(stack.usable() >= 1000);
    }

    #[test]
    fn usable_region_is_writable() {
        let stack = Stack::new(64 * 1024).unwrap();
        let lo = stack.top() - stack.usable();
        // SAFETY: both addresses are inside the usable part of the mapping.
        unsafe {
            (lo as *mut u8).write(1);
            ((stack.top() - 1) as *mut u8).write(2);
        }
    }

    #[test]
    fn pool_reuses_stacks_up_to_its_limit() {
        let mut pool = StackPool::new(1);
        let a = Stack::new(16 * 1024).unwrap();
        let top = a.top();
        assert!(pool.give(a).is_none());
        assert!(pool.give(Stack::new(16 * 1024).unwrap()).is_some());
        assert_eq!(pool.take().unwrap().top(), top);
        assert!(pool.take().is_none());
    }
}
