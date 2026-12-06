use crate::{
    register::{
        hie, hip,
        hstatus::{self, SPV},
        sepc, sstatus,
    },
    CoreInterruptNumber,
};

pub use crate::interrupt::supervisor::*;

/// Checks if a specific core interrupt source is enabled in the current hart (hypervisor mode).
#[inline]
pub fn hs_is_interrupt_enabled<I: CoreInterruptNumber>(interrupt: I) -> bool {
    hie::read().is_enabled(interrupt)
}

/// Disables interrupts for a specific core interrupt source in the current hart (hypervisor mode).
#[inline]
pub fn hs_disable_interrupt<I: CoreInterruptNumber>(interrupt: I) {
    hie::disable(interrupt);
}

/// Enables interrupts for a specific core interrupt source in the current hart (hypervisor mode).
///
/// # Note
///
/// Interrupts will only be triggered if globally enabled in the hart. To do this, use [`enable`].
///
/// # Safety
///
/// Enabling interrupts might break critical sections or other synchronization mechanisms.
/// Ensure that this is called in a safe context where interrupts can be enabled.
#[inline]
pub unsafe fn hs_enable_interrupt<I: CoreInterruptNumber>(interrupt: I) {
    hie::enable(interrupt);
}

/// Checks if a specific core interrupt source is pending in the current hart (hypervisor mode).
#[inline]
pub fn hs_is_interrupt_pending<I: CoreInterruptNumber>(interrupt: I) -> bool {
    hip::read().is_pending(interrupt)
}

/// Execute closure `f` with interrupts disabled in the current hart (hypervisor mode).
/// This closure also provides the SPV bit to indicate if the trap came from VS/VU or HS modes.
///
/// This method does not synchronise multiple harts, so it is not suitable for
/// using as a critical section. See the `critical-section` crate for a cross-platform
/// way to enter a critical section which provides a `CriticalSection` token.
///
/// This crate provides an implementation for `critical-section` suitable for single-hart systems,
/// based on disabling all interrupts. It can be enabled with the `critical-section-single-hart` feature.
#[inline]
pub fn hs_free<F, R>(f: F) -> R
where
    F: FnOnce(SPV) -> R,
{
    let sstatus = sstatus::read();
    let hstatus = hstatus::read();

    // disable interrupts
    disable();

    let r = f(hstatus.spv());

    // If the interrupts were active before our `disable` call, then re-enable
    // them. Otherwise, keep them disabled
    if sstatus.sie() {
        unsafe { enable() };
    }

    r
}

/// Execute closure `f` with interrupts enabled in the current hart (hypervisor mode).
/// This closure also provides the SPV bit to indicate if the trap came from VS/VU or HS modes.
///
/// This method is assumed to be called within an interrupt handler, and allows
/// nested interrupts to occur. After the closure `f` is executed, the [`hstatus`], [`sstatus`],
/// and [`sepc`] registers are properly restored to their previous values.
///
/// # Safety
///
/// - Do not call this function inside a critical section.
/// - This method is assumed to be called within an interrupt handler.
/// - Make sure to clear the interrupt flag that caused the interrupt before calling
///   this method. Otherwise, the interrupt will be re-triggered before executing `f`.
#[inline]
pub unsafe fn hs_nested<F, R>(f: F) -> R
where
    F: FnOnce(SPV) -> R,
{
    let sstatus = sstatus::read();
    let hstatus = hstatus::read();
    let sepc = sepc::read();

    // enable interrupts to allow nested interrupts
    enable();

    let r = f(hstatus.spv());

    // If the interrupts were inactive before our `enable` call, then re-disable
    // them. Otherwise, keep them enabled
    if !sstatus.sie() {
        disable();
    }

    // Restore SSTATUS.SPIE, SSTATUS.SPP, HSTATUS.SPV, and SEPC
    if sstatus.spie() {
        sstatus::set_spie();
    }
    sstatus::set_spp(sstatus.spp());
    hstatus::set_spv(hstatus.spv());
    sepc::write(sepc);

    r
}
