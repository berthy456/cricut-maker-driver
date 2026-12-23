use cricut_maker::driver::Runner;
use cricut_maker::events::Event;
use cricut_maker::job::{Clamp, Job, Point};
use cricut_maker::opcode as op;
use cricut_maker::sim;

fn square() -> Job {
    Job {
        clamp: Clamp::Pen,
        pressure: 120,
        points: vec![
            Point { x: 2.0, y: 1.0, down: false },
            Point { x: 4.0, y: 1.0, down: true },
            Point { x: 4.0, y: 3.0, down: true },
            Point { x: 2.0, y: 3.0, down: true },
            Point { x: 2.0, y: 1.0, down: true },
        ],
    }
}

fn bytes_of(e: &Event) -> Vec<u8> {
    match e {
        Event::Tx { hex, .. } | Event::Rx { hex } => hex
            .split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn handshake_job_and_position_trace_against_the_simulated_maker() {
    let mut events: Vec<Event> = Vec::new();
    let mut runner = Runner::connect(sim::connect(), &mut |e| events.push(e)).unwrap();
    runner.run(&square(), &mut |e| events.push(e)).unwrap();

    let sent: Vec<Vec<u8>> = events.iter().filter(|e| matches!(e, Event::Tx { .. })).map(bytes_of).collect();
    let opcodes: Vec<u8> = sent.iter().map(|f| f[0]).collect();
    assert_eq!(
        opcodes,
        vec![
            op::SET_MACHINE_STATE,
            op::GEOMETRY,
            op::BEGIN_DRAW,
            op::MULTI_DRAW_VECTOR,
            op::END_DRAW,
        ]
    );

    let positions: Vec<(f32, f32)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Position { x, y } => Some((*x, *y)),
            _ => None,
        })
        .collect();
    assert_eq!(
        positions,
        vec![(2.0, 1.0), (4.0, 1.0), (4.0, 3.0), (2.0, 3.0), (2.0, 1.0)]
    );

    assert!(events.iter().any(|e| matches!(e, Event::Done)));
    assert!(!events.iter().any(|e| matches!(e, Event::Error(_))));
}

#[test]
fn streaming_push_flushes_every_thirteen_vectors() {
    let mut events: Vec<Event> = Vec::new();
    let mut runner = Runner::connect(sim::connect(), &mut |e| events.push(e)).unwrap();
    runner.start(&square(), &mut |e| events.push(e)).unwrap();

    for i in 0..30 {
        runner
            .push(
                Point {
                    x: i as f32,
                    y: 0.0,
                    down: i > 0,
                },
                &mut |e| events.push(e),
            )
            .unwrap();
    }
    runner.finish(&mut |e| events.push(e)).unwrap();

    let vector_frames: Vec<usize> = events
        .iter()
        .filter(|e| matches!(e, Event::Tx { hex, .. } if hex.starts_with("43 ")))
        .map(|e| bytes_of(e).len())
        .collect();
    assert_eq!(vector_frames, vec![1 + 13 * 9, 1 + 13 * 9, 1 + 4 * 9]);
}

#[test]
fn the_simulated_maker_presses_go_when_asked() {
    use std::time::Duration;

    let mut events: Vec<Event> = Vec::new();
    let mut runner = Runner::connect(sim::connect(), &mut |e| events.push(e)).unwrap();
    assert!(runner.wait_for_go(Duration::from_secs(5), &mut |e| events.push(e)));

    let pressed = events.iter().find_map(|e| match e {
        Event::Interface { buttons, .. } if *buttons & op::BUTTON_GO != 0 => Some(*buttons),
        _ => None,
    });
    assert_eq!(pressed, Some(0x22));
}

#[test]
fn the_simulated_maker_rejects_set_lights_like_the_real_one() {
    let mut runner = Runner::connect(sim::connect(), &mut |_| {}).unwrap();
    let reply = runner
        .request(&[op::SET_LIGHTS, 0x02, 0x08], &mut |_| {})
        .unwrap();
    assert!(op::is_drop_nak(&reply));
}

#[test]
fn orient_blade_gets_no_reply_and_must_not_be_sent() {
    let mut runner = Runner::connect(sim::connect(), &mut |_| {}).unwrap();
    assert!(runner.request(&[op::ORIENT_BLADE, 0, 0, 0], &mut |_| {}).is_none());
}
