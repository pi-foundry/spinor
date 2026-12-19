//! x86-64 System V (Linux, macOS, the BSDs).
//!
//! Rust follows the platform calling convention, where `rbx`, `rbp` and
//! `r12`..`r15` are callee-saved. Go's internal convention has no
//! callee-saved registers, which is why Go's `gobuf` only stores `sp`, `pc`
//! and `bp`. We must keep six registers plus `rsp`.
//!
//! Not saved: the MXCSR and x87 control words. They are also callee-saved
//! in theory, but Rust code does not change them in practice.

use core::arch::naked_asm;

/// Switch from the current stack to the stack saved at `load_sp`.
///
/// # Safety
///
/// `save_sp` must be valid for a write. `load_sp` must be a stack pointer
/// produced by an earlier `switch` or by [`init_stack`], on a stack that is
/// still mapped and not running on any thread.
#[unsafe(naked)]
pub(crate) unsafe extern "C" fn switch(save_sp: *mut usize, load_sp: usize) {
    naked_asm!(
        // Save the callee-saved registers on the old stack.
        "push rbp",
        "push rbx",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        // Remember where the old stack is, then move to the new one.
        "mov [rdi], rsp",
        "mov rsp, rsi",
        // Restore the registers that were saved on the new stack.
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbx",
        "pop rbp",
        // The return address on the new stack is its "saved pc".
        "ret",
    )
}

/// First code a new spin runs. `init_stack` puts the entry function in
/// `rbx` and its argument in `r12`.
#[unsafe(naked)]
unsafe extern "C" fn trampoline() -> ! {
    naked_asm!(
        "mov rdi, r12", // first argument
        "call rbx",     // entry(arg), which never returns
        "ud2",          // trap if it ever does
    )
}

/// Build the first frame of a new spin on the stack whose highest address
/// is `top`, and return the stack pointer to give to [`switch`].
///
/// Layout, from the returned stack pointer upward: r15, r14, r13, r12 (=
/// `arg`), rbx (= `entry`), rbp (= 0), then the return address
/// (= `trampoline`). After `switch` pops the six registers and `ret`
/// consumes the return address, `rsp` is 16-byte aligned, as the ABI
/// requires before the trampoline's `call`.
///
/// # Safety
///
/// `top` must be the end of a writable region of at least 64 bytes.
pub(crate) unsafe fn init_stack(
    top: usize,
    entry: unsafe extern "C" fn(usize) -> !,
    arg: usize,
) -> usize {
    let top = top & !15;
    let mut sp = top - 8;
    unsafe { (sp as *mut usize).write(trampoline as *const () as usize) };
    // Pushed from rbp (highest) down to r15 (lowest).
    let regs = [0, 0, 0, arg, entry as *const () as usize, 0];
    for value in regs.iter().rev() {
        sp -= 8;
        unsafe { (sp as *mut usize).write(*value) };
    }
    sp
}
