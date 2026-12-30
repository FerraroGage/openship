//! The shop of a phone, on a computer, for the tests: phone <folder>. It prints its address.
fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    let url = openship::alone::start(dir.into(), [1; 32], "0.0.0").expect("it didn't start");
    println!("{url}");
    loop {
        std::thread::park();
    }
}
