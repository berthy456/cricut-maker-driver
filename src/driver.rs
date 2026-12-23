use std::time::{Duration, Instant};

use crate::events::Event;
use crate::job::{self, Job, Point};
use crate::link::Conn;
use crate::opcode as op;
use crate::session;

pub struct Runner {
    conn: Conn,
    session: session::Session,
    pending: Vec<Point>,
}

impl Runner {
    pub fn connect(mut conn: Conn, emit: &mut dyn FnMut(Event)) -> Result<Runner, String> {
        let session = session::connect(&mut conn, emit)?;
        Ok(Runner {
            conn,
            session,
            pending: Vec::new(),
        })
    }

    pub fn request(&mut self, body: &[u8], emit: &mut dyn FnMut(Event)) -> Option<Vec<u8>> {
        session::request(&mut self.conn, &self.session, body, emit)
    }

    pub fn status(&mut self, emit: &mut dyn FnMut(Event)) -> Option<Vec<u8>> {
        self.request(&[op::MACHINE_STATUS, 0, 0, 0], emit)
    }

    pub fn position(&mut self, emit: &mut dyn FnMut(Event)) -> Option<(f32, f32)> {
        let reply = self.request(&[op::READ_POSITION], emit)?;
        op::parse_position(&reply)
    }

    pub fn interface(&mut self, emit: &mut dyn FnMut(Event)) -> Option<(u8, u8)> {
        let reply = self.request(&[op::INTERFACE_STATE], emit)?;
        if reply.len() < 6 {
            return None;
        }
        emit(Event::Interface {
            lights: reply[1],
            buttons: reply[3],
        });
        Some((reply[1], reply[3]))
    }

    pub fn wait_for_go(&mut self, timeout: Duration, emit: &mut dyn FnMut(Event)) -> bool {
        self.request(&[op::CLEAR_BUTTONS, 0x0f], emit);
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some((_, buttons)) = self.interface(emit) {
                if buttons & op::BUTTON_GO != 0 {
                    self.request(&[op::CLEAR_BUTTONS, 0x0f], emit);
                    return true;
                }
            }
        }
        false
    }

    /// Setup frames this Maker accepts, then open the draw.
    pub fn start(&mut self, job: &Job, emit: &mut dyn FnMut(Event)) -> Result<(), String> {
        let setup = [
            job::machine_state(job.clamp, job.pressure),
            job::GEOMETRY.to_vec(),
            vec![op::BEGIN_DRAW, 0, 0, 0],
        ];
        for frame in setup {
            let opcode = frame[0];
            let reply = self.request(&frame, emit).ok_or("no reply")?;
            if op::is_drop_nak(&reply) {
                return Err(format!("machine dropped {}", op::name(opcode)));
            }
        }
        Ok(())
    }

    pub fn push(&mut self, point: Point, emit: &mut dyn FnMut(Event)) -> Result<(), String> {
        self.pending.push(point);
        if self.pending.len() >= op::VECTORS_PER_FRAME {
            return self.flush(emit);
        }
        Ok(())
    }

    pub fn flush(&mut self, emit: &mut dyn FnMut(Event)) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let refs: Vec<&Point> = self.pending.iter().collect();
        let frame = job::vector_frame(&refs);
        self.pending.clear();
        let reply = self.request(&frame, emit).ok_or("no reply")?;
        if op::is_drop_nak(&reply) {
            return Err("machine dropped vectors".into());
        }
        Ok(())
    }

    pub fn finish(&mut self, emit: &mut dyn FnMut(Event)) -> Result<(), String> {
        self.flush(emit)?;
        let reply = self
            .request(&[op::END_DRAW, 0, 0, 0], emit)
            .ok_or("no reply")?;
        if op::is_drop_nak(&reply) {
            return Err("machine dropped EndDraw".into());
        }
        emit(Event::Done);
        Ok(())
    }

    pub fn run(&mut self, job: &Job, emit: &mut dyn FnMut(Event)) -> Result<(), String> {
        self.start(job, emit)?;
        for p in job.points.clone() {
            self.push(p, emit)?;
        }
        self.finish(emit)
    }

    pub fn run_frames(&mut self, frames: &[Vec<u8>], emit: &mut dyn FnMut(Event)) -> Result<(), String> {
        for frame in frames {
            if self.request(frame, emit).is_none() {
                return Err(format!("no reply to {}", op::name(frame[0])));
            }
        }
        emit(Event::Done);
        Ok(())
    }
}
