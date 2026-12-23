//! Faux jeu pour les essais : garde une connexion ouverte, et note tout ce qui lui arrive.
use std::io::Read;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

fn main() {
    let to = std::env::args().nth(1).unwrap_or_else(|| "github.com:443".into());
    let addr: SocketAddr = to.to_socket_addrs().unwrap().find(|a| a.is_ipv4()).unwrap();
    let t = Instant::now();
    let mut link: Option<TcpStream> = None;
    while t.elapsed() < Duration::from_secs(100) {
        let at = t.elapsed().as_secs_f32();
        match &mut link {
            None => match TcpStream::connect_timeout(&addr, Duration::from_secs(1)) {
                Ok(s) => {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
                    println!("{at:.1} connecté");
                    link = Some(s);
                }
                Err(e) => {
                    println!("{at:.1} refusé {:?}", e.kind());
                    std::thread::sleep(Duration::from_millis(500));
                }
            },
            Some(s) => match s.read(&mut [0; 16]) {
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                r => {
                    println!("{at:.1} coupé {:?}", r.map_err(|e| e.kind()));
                    link = None;
                }
            },
        }
    }
}
