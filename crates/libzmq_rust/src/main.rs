fn main() {
    let (major, minor, patch) = zmq_rust::zmq_version_tuple();
    println!("libzmq_rust version: {major}.{minor}.{patch}");
    println!("ZeroMQ Rust implementation");
}
