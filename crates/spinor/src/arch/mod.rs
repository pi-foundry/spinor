//! CPU-specific stack switching.
//!
//! Each architecture provides two things:
//!
//! - `switch(save_sp, load_sp)`: save the callee-saved registers on the
//!   current stack, write the stack pointer to `*save_sp`, load `load_sp`,
//!   restore the registers saved there and return on the new stack.
//!   This is Go's `mcall` (save) and `gogo` (load) in one routine.
//! - `init_stack(top, entry, arg)`: build the first frame of a new spin so
//!   that the first `switch` into it "returns" into a trampoline that calls
//!   `entry(arg)`. This is Go's `gostartcall` + `gobufSetGoexit`.

#[cfg(target_arch = "x86_64")]
mod x86_64;
#[cfg(target_arch = "x86_64")]
pub(crate) use x86_64::{init_stack, switch};

#[cfg(target_arch = "aarch64")]
mod aarch64;
#[cfg(target_arch = "aarch64")]
pub(crate) use aarch64::{init_stack, switch};

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("spinor supports x86-64 and ARM64 (AArch64) for now");

#[cfg(windows)]
compile_error!("spinor does not support Windows yet: see the Platforms section of the README");
