set -e
cd "$(git rev-parse --show-toplevel)/tauri/host"
sed -e 's/bridge_host::/crate::/g' -e 's/^fn main()/pub fn main()/' src/main.rs > src/program.rs
printf 'use std::process::ExitCode;\n\nfn main() -> ExitCode {\n    bridge_host::program::main()\n}\n' > src/main.rs
printf 'pub mod program;\n' >> src/lib.rs
