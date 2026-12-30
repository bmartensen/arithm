//! Command line of Arithm. Without arguments it opens the window, which is `arithm-app`.

fn main() -> std::process::ExitCode {
    arithm::cli::run(std::env::args_os().skip(1).collect())
}
