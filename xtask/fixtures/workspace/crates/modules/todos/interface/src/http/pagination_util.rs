pub fn page_offset(page: u32, size: u32) -> u32 {
    page.saturating_sub(1).saturating_mul(size)
}
