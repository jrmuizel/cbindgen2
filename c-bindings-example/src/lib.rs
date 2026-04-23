#[nomangle]
pub extern "C" fn add(left: u64, right: u64) -> u64 {
    left + right
}


pub fn div(left: u64, right: u64) -> u64 {
    left / right
}
