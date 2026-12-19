use std::{
    path::PathBuf,
    process::{exit, Command},
};
fn main() {
    let exe = std::env::current_exe().expect("Cannot locate launcher");
    let root = exe
        .parent()
        .expect("Cannot locate portable root")
        .to_path_buf();
    if let Err(error) = vijaya_core::update::apply_pending(&root) {
        eprintln!("Cannot apply portable update: {error:#}");
        exit(1);
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let name = if args.is_empty() {
        "vijaya-desktop"
    } else {
        "vijaya"
    };
    let binary: PathBuf = root
        .join("app")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let status = Command::new(&binary)
        .env("VIJAYA_ROOT", &root)
        .current_dir(&root)
        .args(args)
        .status();
    match status {
        Ok(s) => exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("Cannot start {}: {e}", binary.display());
            exit(1)
        }
    }
}
