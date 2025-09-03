use std::collections::{VecDeque, HashMap};
use crate::messages::{Snapshot, INTERP_DELAY_MS};

#[derive(Clone, Debug)]
pub struct InputCmd {
    pub seq: u32,
    pub dt_ms: u16,
    pub up: bool, pub down: bool, pub left: bool, pub right: bool,
    pub aim_x: f32, pub aim_y: f32,
}

pub struct Interpolator {
    // (server_time_ms, snapshot)
    buf: VecDeque<(u32, Snapshot)>,
    // inputs we sent but server hasn't confirmed yet
    pending_inputs: VecDeque<InputCmd>,
    // last server-confirmed input seq (per player)
    last_confirmed: HashMap<u32, u32>, // player_id -> seq
    delay_ms: u32,
    max_buf: usize,
}

impl Interpolator {
    pub fn new() -> Self {
        Self {
            buf: VecDeque::new(),
            pending_inputs: VecDeque::new(),
            last_confirmed: HashMap::new(),
            delay_ms: INTERP_DELAY_MS,
            max_buf: 64,
        }
    }

    pub fn push_snapshot(&mut self, server_time_ms: u32, snap: Snapshot) {
        // Update reconciliation marker for our player
        self.last_confirmed.insert(snap.you_id, snap.last_applied_input_seq);

        self.buf.push_back((server_time_ms, snap));
        while self.buf.len() > self.max_buf {
            self.buf.pop_front();
        }

        // Drop confirmed inputs
        if let Some(&seq_ok) = self.last_confirmed.get(&self.you_id()) {
            while let Some(front) = self.pending_inputs.front() {
                if front.seq <= seq_ok { self.pending_inputs.pop_front(); } else { break; }
            }
        }
    }

    pub fn register_sent_input(&mut self, input: InputCmd) {
        self.pending_inputs.push_back(input);
        while self.pending_inputs.len() > 128 {
            self.pending_inputs.pop_front();
        }
    }

    pub fn you_id(&self) -> u32 {
        // latest you_id from newest snapshot if available
        self.buf.back().map(|(_, s)| s.you_id).unwrap_or(0)
    }

    /// Sample an interpolated snapshot for a given client local time (ms)
    pub fn sample(&self, render_time_ms: u32) -> Option<Snapshot> {
        if self.buf.is_empty() { return None; }
        let target = render_time_ms.saturating_sub(self.delay_ms);

        // Find bracketing snapshots A <= target < B
        let mut a: Option<(u32, &Snapshot)> = None;
        let mut b: Option<(u32, &Snapshot)> = None;

        for (t, s) in self.buf.iter() {
            if *t <= target { a = Some((*t, s)); }
            else { b = Some((*t, s)); break; }
        }

        match (a, b) {
            (Some((_ta, sa)), Some((tb, sb))) => {
                let ta = _ta;
                let t = ((target - ta) as f32) / ((tb - ta) as f32).max(1.0);
                Some(lerp_snapshot(sa, sb, t))
            }
            (Some((_t, s)), None) => Some(s.clone()), // past end -> hold last
            (None, Some((_t, s))) => Some(s.clone()), // before first -> hold first
            _ => None,
        }
    }

    /// Server authoritative: no client-side reconciliation/prediction.
    pub fn reconcile_you(&self, snap: Snapshot) -> Snapshot { snap }
}

// -------- helpers --------
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

fn lerp_snapshot(a: &Snapshot, b: &Snapshot, t: f32) -> Snapshot {
    // same metadata from the later snapshot (b)
    let mut out = b.clone();

    // LERP players by id
    for p in &mut out.players {
        if let Some(pa) = a.players.iter().find(|q| q.id == p.id) {
            p.x = lerp(pa.x, p.x, t);
            p.y = lerp(pa.y, p.y, t);
            p.angle = lerp(pa.angle, p.angle, t);
        }
    }
    // LERP bullets by id
    for bl in &mut out.bullets {
        if let Some(ba) = a.bullets.iter().find(|q| q.id == bl.id) {
            bl.x = lerp(ba.x, bl.x, t);
            bl.y = lerp(ba.y, bl.y, t);
        }
    }
    out
}
