use std::process::ExitCode;

fn main() -> ExitCode {
    match wayfind::run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("wayfind: {error:#}");
            ExitCode::FAILURE
        }
    }
}
