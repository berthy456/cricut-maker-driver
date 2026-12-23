use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use cricut_maker::driver::Runner;
use cricut_maker::events::{hex, Event};
use cricut_maker::job::{self, Job, Point};
use cricut_maker::link::{PipeTransport, Transport};
use cricut_maker::opcode as op;
use cricut_maker::sim;

const DEFAULT_ADDR: &str = "127.0.0.1:53115";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str).unwrap_or("") {
        "frames" => cmd_frames(&args),
        "sim" => cmd_run(&args, "sim"),
        "job" => cmd_run(&args, &flag(&args, "--transport").unwrap_or_default()),
        "serve" => cmd_serve(&args),
        _ => {
            usage();
            1
        }
    };
    std::process::exit(code);
}

fn usage() {
    eprintln!(
        "cricut-maker <command> [options]\n\
         \n\
         \x20 frames --job FILE            print the wire frames a job produces\n\
         \x20 sim    [--job FILE]          run a job against the simulated machine\n\
         \x20 job    --transport sim|pipe  run a job over a transport\n\
         \x20 serve  [--addr HOST:PORT]    JSON-line job daemon for inkcut\n\
         \n\
         \x20 --job FILE     newline-delimited JSON job\n\
         \x20 --frames FILE  hex frame bodies, one per line (the Swift driver format)\n\
         \x20 --pipe PATH    byte pipe to the RFCOMM shim\n"
    );
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn read_job(args: &[String]) -> Result<(Job, Option<Vec<Vec<u8>>>), String> {
    if let Some(path) = flag(args, "--frames") {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {}", path, e))?;
        return Ok((Job::default(), Some(job::from_hex_frames(&text)?)));
    }
    let text = match flag(args, "--job") {
        Some(path) => std::fs::read_to_string(&path).map_err(|e| format!("{}: {}", path, e))?,
        None => {
            let mut t = String::new();
            std::io::stdin().read_to_string(&mut t).map_err(|e| e.to_string())?;
            t
        }
    };
    Ok((job::from_json_lines(&text)?, None))
}

fn cmd_frames(args: &[String]) -> i32 {
    let (job, raw) = match read_job(args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    for f in raw.unwrap_or_else(|| job::frames(&job)) {
        println!("{}  {}", op::name(f[0]), hex(&f));
    }
    0
}

fn open_transport(kind: &str, args: &[String]) -> Result<cricut_maker::link::Conn, String> {
    match kind {
        "sim" => Ok(sim::connect()),
        "pipe" => PipeTransport {
            path: flag(args, "--pipe"),
        }
        .open(),
        other => Err(format!("unknown transport {:?}", other)),
    }
}

fn cmd_run(args: &[String], kind: &str) -> i32 {
    let (job, raw) = match read_job(args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    let conn = match open_transport(kind, args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    let mut emit = |e: Event| println!("{}", e.to_json());
    let mut runner = match Runner::connect(conn, &mut emit) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {}", e);
            return 2;
        }
    };
    let result = match raw {
        Some(frames) => runner.run_frames(&frames, &mut emit),
        None => runner.run(&job, &mut emit),
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {}", e);
            4
        }
    }
}

fn cmd_serve(args: &[String]) -> i32 {
    let addr = flag(args, "--addr").unwrap_or_else(|| DEFAULT_ADDR.to_string());
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot bind {}: {}", addr, e);
            return 1;
        }
    };
    eprintln!("cricut-maker serving {}", addr);
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                if let Err(e) = handle_client(s, args) {
                    eprintln!("client: {}", e);
                }
            }
            Err(e) => eprintln!("accept: {}", e),
        }
    }
    0
}

struct Emitter {
    stream: TcpStream,
}

impl Emitter {
    fn try_clone(&self) -> Result<Emitter, String> {
        Ok(Emitter {
            stream: self.stream.try_clone().map_err(|e| e.to_string())?,
        })
    }

    fn emit(&mut self, e: Event) {
        let _ = self.stream.write_all(e.to_json().to_string().as_bytes());
        let _ = self.stream.write_all(b"\n");
        let _ = self.stream.flush();
    }
}

fn handle_client(stream: TcpStream, args: &[String]) -> Result<(), String> {
    stream.set_nodelay(true).ok();
    let emitter = Emitter {
        stream: stream.try_clone().map_err(|e| e.to_string())?,
    };

    let mut runner: Option<Runner> = None;
    let mut job = Job::default();

    for line in BufReader::new(stream).lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        let kind = v.get("t").and_then(|t| t.as_str()).unwrap_or("");

        if kind == "job" {
            if let Some(c) = v.get("clamp").and_then(|c| c.as_str()) {
                job.clamp = job::clamp_name(c)?;
            }
            if let Some(p) = v.get("pressure").and_then(|p| p.as_f64()) {
                job.pressure = p.clamp(0.0, 65535.0) as u16;
            }
            let conn = open_transport(&flag(args, "--transport").unwrap_or_else(|| "sim".into()), args)?;
            let mut connect_emitter = emitter.try_clone()?;
            let mut conn_emitter = emitter.try_clone()?;
            let mut start_emit = |e: Event| conn_emitter.emit(e);
            let mut connect_emit = |e: Event| connect_emitter.emit(e);
            let mut r = Runner::connect(conn, &mut connect_emit)?;
            r.start(&job, &mut start_emit)?;
            runner = Some(r);
            continue;
        }

        let r = runner.as_mut().ok_or("job message must come first")?;
        let mut sink = emitter.try_clone()?;
        let mut emit = |e: Event| sink.emit(e);
        match kind {
            "move" => {
                let x = v.get("x").and_then(|x| x.as_f64()).ok_or("move needs x")? as f32;
                let y = v.get("y").and_then(|y| y.as_f64()).ok_or("move needs y")? as f32;
                let down = v.get("down").and_then(|d| d.as_bool()).unwrap_or(false);
                r.push(Point { x, y, down }, &mut emit)?;
            }
            "go" => {
                if !r.wait_for_go(std::time::Duration::from_secs(180), &mut emit) {
                    emit(Event::Error("no Go press".into()));
                }
            }
            "status" => {
                r.status(&mut emit);
            }
            "position" => {
                if let Some((x, y)) = r.position(&mut emit) {
                    emit(Event::Position { x, y });
                }
            }
            "end" => {
                r.finish(&mut emit)?;
                break;
            }
            other => return Err(format!("unknown message {}", other)),
        }
    }
    Ok(())
}

