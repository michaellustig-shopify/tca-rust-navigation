fn main() {
    eprintln!("ERROR: Trinity is not initialized. Run `trinity init` first.");
    eprintln!("Trinity ensures your documentation, tests, and source code stay in sync.");
    eprintln!("This will scan your codebase and may use API tokens. See `trinity init --help`.");
    std::process::exit(1);
}
