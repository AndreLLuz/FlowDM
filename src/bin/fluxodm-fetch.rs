//! Experimental single-connection transport. Separate from the visual demo.
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../transport.rs"]
mod transport;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../volume_quota.rs"]
mod volume_quota;
fn main() {
    #[cfg(windows)]
    {
        let args: Vec<_> = std::env::args_os().collect();
        if args.len() != 3 {
            eprintln!("Uso: fluxodm-fetch <URL HTTP/HTTPS> <destino absoluto novo>");
            std::process::exit(2);
        }
        let Some(url) = args[1].to_str() else {
            std::process::exit(2)
        };
        match transport::download(url, std::path::Path::new(&args[2]), |bytes, total| {
            if let Some(total) = total {
                eprint!("\r{bytes} / {total} bytes");
            } else {
                eprint!("\r{bytes} bytes");
            }
        }) {
            Ok(bytes) => println!("\nConcluído: {bytes} bytes."),
            Err(error) => {
                eprintln!("\nFalha: {error}");
                std::process::exit(1);
            }
        }
    }
}
