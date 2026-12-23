//! Faux jeu et faux serveur pour les essais. Chacun garde sa connexion ouverte, et note tout ce qui lui arrive.
use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = Instant::now();
    if a[1] == "serveur" {
        for (n, s) in TcpListener::bind(&a[2]).unwrap().incoming().flatten().enumerate() {
            println!("{:.1} arrivée {n}", t.elapsed().as_secs_f32());
            std::thread::spawn(move || {
                let r = (&s).read(&mut [0; 16]);
                println!("{:.1} départ {n} {:?}", t.elapsed().as_secs_f32(), r.map_err(|e| e.kind()));
            });
        }
    }
    let addr: SocketAddr = a[1].parse().unwrap();
    let mut link: Option<TcpStream> = None;
    while t.elapsed() < Duration::from_secs(150) {
        let at = t.elapsed().as_secs_f32();
        match &mut link {
            None => match TcpStream::connect_timeout(&addr, Duration::from_secs(1)) {
                Ok(s) => {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(100)));
                    println!("{at:.1} connecté");
                    link = Some(s);
                }
                Err(e) => {
                    println!("{at:.1} refusé {:?}", e.kind());
                    std::thread::sleep(Duration::from_millis(300));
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
