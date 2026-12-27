fn main() {
    if let Err(error) = poe2_overlay::run(std::env::args().skip(1)) {
        eprintln!("poe2-overlay: {error}");
        std::process::exit(2);
    }
}
