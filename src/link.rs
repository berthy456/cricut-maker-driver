use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::frame;

pub struct Conn {
    tx: Sender<Vec<u8>>,
    bytes: Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pending: VecDeque<(u16, Vec<u8>)>,
}

impl Conn {
    pub fn new(tx: Sender<Vec<u8>>, bytes: Receiver<Vec<u8>>) -> Conn {
        Conn {
            tx,
            bytes,
            buf: Vec::new(),
            pending: VecDeque::new(),
        }
    }

    pub fn send(&self, data: &[u8]) -> Result<(), String> {
        self.tx
            .send(data.to_vec())
            .map_err(|_| "transport writer closed".to_string())
    }

    pub fn recv_frame(&mut self, timeout: Duration) -> Option<(u16, Vec<u8>)> {
        if let Some(f) = self.pending.pop_front() {
            return Some(f);
        }
        let deadline = Instant::now() + timeout;
        loop {
            for f in frame::take_frames(&mut self.buf) {
                self.pending.push_back(f);
            }
            if let Some(f) = self.pending.pop_front() {
                return Some(f);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            match self.bytes.recv_timeout(left) {
                Ok(chunk) => self.buf.extend_from_slice(&chunk),
                Err(_) => return None,
            }
        }
    }
}

/// A transport that yields a connected `Conn`.
pub trait Transport {
    fn open(&mut self) -> Result<Conn, String>;
}

/// Bridges a byte stream to a `Conn`, framing inbound bytes on a reader thread.
pub fn spawn_stream<R, W>(reader: R, writer: W) -> Conn
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let (btx, brx) = mpsc::channel::<Vec<u8>>();
    let mut reader = reader;
    let mut writer = writer;

    thread::spawn(move || {
        let mut buf = vec![0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if btx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    thread::spawn(move || {
        while let Ok(chunk) = rx.recv() {
            if writer.write_all(&chunk).is_err() {
                break;
            }
            let _ = writer.flush();
        }
    });

    Conn {
        tx,
        bytes: brx,
        buf: Vec::new(),
        pending: VecDeque::new(),
    }
}

/// Talks to a byte pipe: how the macOS RFCOMM shim is attached.
pub struct PipeTransport {
    pub path: Option<String>,
}

impl Transport for PipeTransport {
    fn open(&mut self) -> Result<Conn, String> {
        if let Some(p) = &self.path {
            // O_RDWR on a FIFO returns without waiting for the other end.
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(p)
                .map_err(|e| format!("cannot open {}: {}", p, e))?;
            let reader = file.try_clone().map_err(|e| e.to_string())?;
            return Ok(spawn_stream(reader, file));
        }
        Ok(spawn_stream(PipeIn, PipeOut))
    }
}

struct PipeIn;
struct PipeOut;

impl Read for PipeIn {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::io::stdin().read(buf)
    }
}

impl Write for PipeOut {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = std::io::stdout().write(buf)?;
        std::io::stdout().flush()?;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stdout().flush()
    }
}
