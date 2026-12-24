//! Crash in very fast searches. A part of a results page asks its model which place an item has (AMP.Services). The model answers "none"
//! when the item is not in its list, but does not look whether there still is a list: a page that has just been replaced has given it up.
//! Here the way for "no list" leads to the model's own answer "none".
#[cfg(windows)]
pub unsafe fn hook(services: *mut u8) {
    const PLACE: usize = 0x78646d;
    // test rcx,rcx; jz +7 (goes on with no list); ... test r15b,r15b; jz "none"
    const CODE: [u8; 12] = [0x48, 0x85, 0xc9, 0x74, 0x07, 0x48, 0x8b, 0x01, 0xff, 0x50, 0x08, 0x90];
    const NONE: [u8; 5] = [0x45, 0x84, 0xff, 0x0f, 0x84];
    // The size of the DLL in memory, from its header.
    let size = std::ptr::read_unaligned(services.add(std::ptr::read_unaligned(services.add(0x3c) as *const u32) as usize + 0x50) as *const u32) as usize;
    if size < PLACE + 0x40 { crate::diag::trace("empty list: unknown AMP.Services.dll build, left as it is"); return; }
    let at = |o: usize, n: usize| std::slice::from_raw_parts(services.add(PLACE + o), n);
    if at(0, 12) != CODE || at(0x2f, 5) != NONE { crate::diag::trace("empty list: unknown AMP.Services.dll build, left as it is"); return; }
    crate::diag::patch(services.add(PLACE + 4), &[0x2d]);   // to that second jz, which is taken because the zero flag still stands
    crate::diag::trace("empty list: repaired");
}
