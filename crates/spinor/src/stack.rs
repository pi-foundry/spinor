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
    #[cfg_attr(not(test), allow(dead_code))]
    guard: usize,
}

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
    #[cfg_attr(not(test), allow(dead_code))]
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

/// Finished stacks kept for reuse, like Go's `gFree` list.
pub(crate) struct StackPool {
    size: usize,
    free: Vec<Stack>,
    max_free: usize,
}

impl StackPool {
    pub(crate) fn new(size: usize, max_free: usize) -> StackPool {
        StackPool {
            size,
            free: Vec::new(),
            max_free,
        }
    }

    pub(crate) fn take(&mut self) -> io::Result<Stack> {
        match self.free.pop() {
            Some(stack) => Ok(stack),
            None => Stack::new(self.size),
        }
    }

    pub(crate) fn give(&mut self, stack: Stack) {
        if self.free.len() < self.max_free {
            self.free.push(stack);
        }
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
    fn pool_reuses_stacks() {
        let mut pool = StackPool::new(16 * 1024, 4);
        let a = pool.take().unwrap();
        let top = a.top();
        pool.give(a);
        assert_eq!(pool.take().unwrap().top(), top);
    }
}
