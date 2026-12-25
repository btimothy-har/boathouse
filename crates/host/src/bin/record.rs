fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    hopper_host::git::record(&args);
}
