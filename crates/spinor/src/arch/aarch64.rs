//! ARM64 (AArch64) for the standard procedure call standard, AAPCS64, as
//! Linux uses it and as Apple uses it on Apple silicon Macs.
//!
//! Callee-saved under AAPCS64: `x19`..`x28`, the frame pointer `x29`, the
//! link register `x30` (it holds the return address: ARM's `bl` puts it
//! there instead of on the stack), and the low 64 bits of `v8`..`v15`,
//! which are `d8`..`d15`. Go's own ARM64 `gogo` restores `sp`, `bp` (`x29`)
//! and `lr` (`x30`) from the `gobuf`, and nothing else, because Go's
//! internal convention keeps no other registers across a call. Rust code
//! follows AAPCS64, so we keep all twenty.
//!
//! `x18` is not touched: Apple reserves it for the platform, and on Linux
//! it is an ordinary scratch register that no caller expects to keep.
//!
//! Not saved: the FPCR and FPSR control registers, for the same reason as
//! MXCSR on x86-64: Rust code does not change them.

use core::arch::naked_asm;

/// Switch from the current stack to the stack saved at `load_sp`.
///
/// The frame it leaves on the old stack, from the saved stack pointer
/// upward (160 bytes, a multiple of 16 as AAPCS64 requires for `sp`):
/// `x19 x20 x21 x22 x23 x24 x25 x26 x27 x28 x29 x30 d8 d9 d10 d11 d12 d13
/// d14 d15`.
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
        "sub sp, sp, #160",
        "stp x19, x20, [sp, #0]",
        "stp x21, x22, [sp, #16]",
        "stp x23, x24, [sp, #32]",
        "stp x25, x26, [sp, #48]",
        "stp x27, x28, [sp, #64]",
        "stp x29, x30, [sp, #80]",
        "stp d8, d9, [sp, #96]",
        "stp d10, d11, [sp, #112]",
        "stp d12, d13, [sp, #128]",
        "stp d14, d15, [sp, #144]",
        // Remember where the old stack is, then move to the new one.
        // `sp` cannot be stored directly, so it goes through `x2`.
        "mov x2, sp",
        "str x2, [x0]",
        "mov sp, x1",
        // Restore the registers that were saved on the new stack.
        "ldp x19, x20, [sp, #0]",
        "ldp x21, x22, [sp, #16]",
        "ldp x23, x24, [sp, #32]",
        "ldp x25, x26, [sp, #48]",
        "ldp x27, x28, [sp, #64]",
        "ldp x29, x30, [sp, #80]",
        "ldp d8, d9, [sp, #96]",
        "ldp d10, d11, [sp, #112]",
        "ldp d12, d13, [sp, #128]",
        "ldp d14, d15, [sp, #144]",
        "add sp, sp, #160",
        // Return to the restored `x30`: the new stack's "saved pc".
        "ret",
    )
}

/// First code a new spin runs. `init_stack` puts the entry function in
/// `x19` and its argument in `x20`; the first `switch` "returns" here.
#[unsafe(naked)]
unsafe extern "C" fn trampoline() -> ! {
    naked_asm!(
        "mov x0, x20", // first argument
        "blr x19",     // entry(arg), which never returns
        "brk #1",      // trap if it ever does
    )
}

/// Build the first frame of a new spin on the stack whose highest address
/// is `top`, and return the stack pointer to give to [`switch`].
///
/// The frame has the layout `switch` restores: `x19` = `entry`, `x20` =
/// `arg`, `x29` = 0 (the end of the frame-pointer chain, for debuggers),
/// `x30` = `trampoline`, and zeros elsewhere. After `switch` pops it, `sp`
/// is `top`, 16-byte aligned, as AAPCS64 requires at every call.
///
/// # Safety
///
/// `top` must be the end of a writable region of at least 176 bytes.
pub(crate) unsafe fn init_stack(
    top: usize,
    entry: unsafe extern "C" fn(usize) -> !,
    arg: usize,
) -> usize {
    let top = top & !15;
    let sp = top - 160;
    let mut frame = [0usize; 20];
    frame[0] = entry as *const () as usize; // x19
    frame[1] = arg; // x20
    frame[10] = 0; // x29
    frame[11] = trampoline as *const () as usize; // x30
    for (i, value) in frame.iter().enumerate() {
        unsafe { ((sp + i * 8) as *mut usize).write(*value) };
    }
    sp
}
