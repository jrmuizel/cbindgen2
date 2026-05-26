#[nomangle]
pub extern "C" fn add(left: u64, right: u64) -> u64 {
    left + right
}


pub fn div(left: u64, right: u64) -> u64 {
    left / right
}

// This is a simple macro named `say_hello`.
macro_rules! make_mouse {
    // `()` indicates that the macro takes no argument.
    () => {
        // The macro will expand into the contents of this block.
        pub fn mouse(i: u64) -> u64 { i + 1}
    };
}


make_mouse!();