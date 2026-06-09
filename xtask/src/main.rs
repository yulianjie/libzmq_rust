fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        println!("Usage: xtask <command>");
        println!("Commands:");
        println!("  gen-header      Generate zmq.h via cbindgen");
        println!("  unsafe-ratio    Measure unsafe code ratio");
        println!("  perf-compare    Compare performance with C++ baseline");
        return;
    }
    match args[1].as_str() {
        "gen-header" => println!("TODO: generate zmq.h"),
        "unsafe-ratio" => println!("TODO: measure unsafe ratio"),
        "perf-compare" => println!("TODO: compare performance"),
        cmd => eprintln!("Unknown command: {cmd}"),
    }
}
