fn main() {
    if let Err(problem) = quietboard::run() {
        eprintln!("Quietboard failed to start: {problem}");
    }
}
