mod abi;
mod hexutil;

use std::env;
use std::process::ExitCode;

fn usage(program: &str) -> String {
    format!("usage: {program} <type[,type...]> <hex-data>")
}

fn run(args: &[String]) -> Result<(), String> {
    let program = args.first().map(String::as_str).unwrap_or("abidec");
    if args.len() != 3 {
        return Err(usage(program));
    }
    let specs: Vec<&str> = args[1].split(',').collect();
    if specs.iter().any(|spec| spec.trim().is_empty()) {
        return Err(String::from("empty type in type list"));
    }
    let types = specs
        .iter()
        .map(|spec| abi::AbiType::parse(spec.trim()))
        .collect::<Result<Vec<_>, _>>()?;
    let data = hexutil::parse_hex(&args[2])?;
    let values = abi::decode_static(&types, &data)?;
    for (abi_type, value) in types.iter().zip(values.iter()) {
        println!("{} {}", abi_type.as_str(), value);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}
